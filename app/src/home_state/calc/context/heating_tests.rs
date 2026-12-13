//! Exercise the real home-state providers and the radiator plan without dispatching commands.
use super::*;
use crate::{
    automation::{RuleEvaluationContext, RuleResult, resource_plans},
    command::{Command, CommandTarget, HeatingTargetState, SetHeatingTarget},
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius as C, Percent},
    },
    device_state::{DeviceAvailabilityConfig, DeviceStateModule},
    home_state::{
        HeatingActive, HeatingMode, HeatingPermitted, HeatingRequired, HeatingSetPoint, StateSnapshot,
        TargetHeatingMode, ValveOpening, Ventilation, calc::calculate_state_data,
    },
    trigger::TriggerModule,
};
use infrastructure::{EventBus, Mqtt, SQLiteDatabase};

// The clients need a database, but no adapter or MQTT event loop runs in this test.
async fn clients(db: SQLiteDatabase) -> anyhow::Result<(DeviceStateClient, TriggerClient)> {
    let mut mqtt = Mqtt::connect("localhost", 1883, "heating-test");
    let devices = DeviceStateModule::new(
        &mut mqtt,
        "tasmota",
        "z2m",
        "ha",
        "http://localhost",
        "test",
        "lg",
        EventBus::new(1).subscribe(),
        "http://localhost",
        "test",
        DeviceAvailabilityConfig {
            default_offline_after: t!(1 hours),
            overrides: vec![],
        },
        db.clone(),
        tokio::sync::mpsc::channel(1).1,
        vec![],
    )
    .await?;
    Ok((devices.client(), TriggerModule::new(db)?.client()))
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
    let (devices, triggers) = clients(SQLiteDatabase::open(&file.0)?).await?;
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
                let data = calculate_state_data(&ctx, &ids, t!(1 hours ago), false);
                let snapshot = StateSnapshot::new(StateCalculationResult::new(t!(now), data));
                let rules = RuleEvaluationContext::new(snapshot, vec![]);
                let mut selected = None;
                for action in &actions {
                    match action.evaluate(&rules)? {
                        RuleResult::Skip => continue,
                        RuleResult::Execute(Command::SetHeating(command)) => {
                            selected = Some(command.target_state);
                            break;
                        }
                        other => anyhow::bail!("Unexpected heating result: {other:?}"),
                    }
                }
                let expected = expected.map_or(HeatingTargetState::Off, |opening| HeatingTargetState::Heat {
                    target_temperature: Range::new(C(18.0), C(19.0)),
                    demand: Percent(opening),
                });
                assert_eq!(selected, Some(expected), "room {room}, surface {surface}, active {active}");
            }
            Ok(())
        })
        .await
}
