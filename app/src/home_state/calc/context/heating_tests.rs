//! Exercise the real home-state providers and the radiator plan without dispatching commands.
use super::*;
use crate::{
    automation::{RuleEvaluationContext, decide, resource_plans},
    command::{Command, CommandTarget, HeatingTargetState, SetHeatingTarget},
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius as C, Percent},
    },
    device_state::DeviceAvailabilityConfig,
    home_state::{
        HeatingActive, HeatingMode, HeatingPermitted, HeatingRequired, HeatingSetPoint, StateSnapshot,
        TargetHeatingMode, ValveOpening, Ventilation,
    },
    trigger::TriggerModule,
};
use infrastructure::{SQLiteDatabase, event_channel};

fn clients(db: SQLiteDatabase) -> anyhow::Result<(DeviceStateClient, TriggerClient)> {
    let devices = DeviceStateClient::new(
        db.clone(),
        DeviceAvailabilityConfig {
            default_offline_after: t!(1 hours),
            overrides: vec![],
        },
        tokio::sync::watch::channel(()).0,
        event_channel(1, "updates").0,
    )?;
    Ok((devices, TriggerModule::new(db, event_channel(1, "triggers").0)?.client()))
}

struct TestFile(std::path::PathBuf);

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[tokio::test]
async fn temperatures_and_activity_drive_the_radiator_command() -> anyhow::Result<()> {
    let path = std::env::temp_dir().join(format!("rusty-heating-{}.sqlite", std::process::id()));
    std::fs::File::create_new(&path)?;
    let file = TestFile(path);
    let (devices, triggers) = clients(SQLiteDatabase::open(&file.0)?)?;
    let radiator = Radiator::LivingRoomBig;
    let zone = radiator.heating_zone();
    let target = CommandTarget::from(SetHeatingTarget { device: radiator });
    let (_, actions) = resource_plans()
        .into_iter()
        .find(|(t, _)| t == &target)
        .ok_or_else(|| anyhow::anyhow!("Missing radiator plan"))?;
    DateTime::from_static_iso("2026-01-01T12:00:00Z")
        .eval_timeshifted(async {
            // EnergySaving: 18–19 °C. Idle starts have no configured opening; running cycles have no estimate.
            for (room, surface, active, expected) in [
                (18.0, 20.0, false, Some(12.0)),
                (18.5, 20.0, false, None),
                (18.5, 20.0, true, Some(25.0)),
                (19.0, 20.0, true, None),
                (17.0, 40.0, true, None),
            ] {
                let ctx =
                    StateCalculationContext::new(devices.clone(), triggers.clone(), StateCalculationResult::default());
                for value in [
                    HomeStateValue::Ventilation(Ventilation::Room(zone.room_with_window()), false),
                    HomeStateValue::TargetHeatingMode(TargetHeatingMode::HeatingZone(zone), HeatingMode::EnergySaving),
                    HomeStateValue::Temperature(zone.room_temperature(), C(room)),
                    HomeStateValue::Temperature(radiator.surface_temperature(), C(surface)),
                    HomeStateValue::HeatingActive(HeatingActive::Radiator(radiator), active),
                    if active {
                        HomeStateValue::ValveOpening(ValveOpening::Configured(radiator), Percent(20.0))
                    } else {
                        HomeStateValue::ValveOpening(ValveOpening::BarelyWarm(radiator), Percent(8.0))
                    },
                ] {
                    ctx.current
                        .insert(HomeStateId::from(&value), DataPoint::new(value, t!(30 minutes ago)));
                }
                let ids = [
                    Ventilation::Room(zone.room_with_window()).into(),
                    TargetHeatingMode::HeatingZone(zone).into(),
                    HeatingSetPoint::HeatingZone(zone).into(),
                    HeatingPermitted::Radiator(radiator).into(),
                    HeatingRequired::Radiator(radiator).into(),
                    ValveOpening::Target(radiator).into(),
                ];
                let result = ctx.calculate_state_data(&ids, t!(1 hours), false);
                let snapshot = StateSnapshot::new(result);
                let rules = RuleEvaluationContext::new(snapshot, vec![]);
                let decision =
                    decide(&target, &actions, &rules)?.ok_or_else(|| anyhow::anyhow!("No heating command"))?;
                assert_eq!(decision.trigger_id, None);
                let Command::SetHeating(command) = decision.command else {
                    anyhow::bail!("Expected heating command")
                };
                let expected = expected.map_or(HeatingTargetState::Off, |opening| HeatingTargetState::Heat {
                    target_temperature: Range::new(C(18.0), C(19.0)),
                    demand: Percent(opening),
                });
                assert_eq!(
                    command.target_state, expected,
                    "room {room}, surface {surface}, active {active}"
                );
            }
            Ok(())
        })
        .await
}

#[tokio::test]
async fn temperature_change_reads_history_before_retention_and_commit() -> anyhow::Result<()> {
    use crate::home_state::{Temperature, TemperatureChange};

    let path = std::env::temp_dir().join(format!("rusty-history-{}.sqlite", rand::random::<u64>()));
    std::fs::File::create_new(&path)?;
    let file = TestFile(path);
    let (devices, triggers) = clients(SQLiteDatabase::open(&file.0)?)?;
    DateTime::from_static_iso("2026-01-01T12:00:00Z")
        .eval_timeshifted(async {
            let radiator = Radiator::LivingRoomBig;
            let temp = Temperature::Radiator(radiator);
            let change = TemperatureChange::Radiator(radiator);
            let outside = Temperature::Outside;
            let point = |id, value, time| DataPoint::new(HomeStateValue::Temperature(id, C(value)), time);
            let history = DataFrame::new([
                point(temp, 20., t!(10 minutes ago)),
                point(temp, 21., t!(2 minutes ago)),
            ]);
            let old_outside = DataFrame::new([point(outside, 7., t!(1 hours ago))]);
            let previous = StateCalculationResult::new(
                t!(2 minutes ago),
                [(temp.into(), history), (outside.into(), old_outside)].into(),
            );
            let old_snapshot = StateSnapshot::new(&previous);
            let ctx = StateCalculationContext::new(devices, triggers, previous);
            ctx.current.insert(temp.into(), point(temp, 22., t!(now)));

            // The ten-minute-old sample is needed for the rate, but expires in this update.
            let result = ctx.calculate_state_data(&[temp.into(), change.into(), outside.into()], t!(1 minutes), false);
            let snapshot = StateSnapshot::new(&result);
            assert_eq!(snapshot.try_get(change)?.value.per_hour(), C(12.));
            assert_eq!(old_snapshot.try_get(temp)?.value, C(21.));
            assert_eq!(snapshot.try_get(temp)?.value, C(22.));
            assert_eq!(snapshot.try_get(outside)?.timestamp, t!(1 hours ago));
            let history = result
                .data_frame(temp.into(), t!(1 hours ago))
                .ok_or_else(|| anyhow::anyhow!("missing temperature history"))?;
            assert_eq!(history.iter_dt().collect::<Vec<_>>(), [t!(2 minutes ago), t!(now)]);
            Ok(())
        })
        .await
}
