//! Exercise the real home-state calculations and the radiator plan without dispatching commands.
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
        ControlMode, HeatingAction, HeatingActive, HeatingControlMode, HeatingReason, HeatingScenario, HeatingSetPoint,
        LivingRoomScenario, PanelWarmth, PanelWarmthDemand, Presence, RadiatorAction, RadiatorReason, Scenario,
        StateSnapshot, ValveOpening, Ventilation,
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

fn assert_point<T: std::fmt::Debug + PartialEq>(actual: DataPoint<T>, value: T, changed_at: DateTime) {
    assert_eq!(actual.value, value);
    assert_eq!(actual.timestamp, changed_at);
}

#[tokio::test]
async fn temperatures_and_activity_drive_the_radiator_command() -> anyhow::Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
    let radiator = Radiator::LivingRoomBig;
    let zone = radiator.heating_zone();
    let target = CommandTarget::from(SetHeatingTarget { device: radiator });
    let plan = resource_plans()
        .into_iter()
        .find(|p| p.target == target)
        .ok_or_else(|| anyhow::anyhow!("Missing radiator plan"))?;
    DateTime::from_static_iso("2026-01-01T12:00:00Z")
        .eval_timeshifted(async {
            // Living room during the day: 18–19 °C. Idle starts have no configured opening; running cycles have no estimate.
            for (room, surface, active, expected) in [
                (18.0, 20.0, false, Some(12.0)),
                (18.5, 20.0, false, None),
                (18.5, 20.0, true, Some(20.0)),
                (18.5, 30.0, true, Some(15.0)),
                (19.0, 20.0, true, None),
                (17.0, 40.0, true, None),
            ] {
                let ctx =
                    StateCalculationContext::new(devices.clone(), triggers.clone(), StateCalculationResult::default());
                for value in [
                    HomeStateValue::Ventilation(Ventilation::Room(zone.room_with_window()), false),
                    HomeStateValue::Presence(Presence::AtHomeDennis, true),
                    HomeStateValue::Presence(Presence::AtHomeSabine, false),
                    HomeStateValue::Presence(Presence::LivingRoomCouch, false),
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
                    HeatingControlMode::HeatingZone(zone).into(),
                    HeatingScenario::HeatingZone(zone).into(),
                    HeatingSetPoint::Comfort(zone).into(),
                    HeatingSetPoint::BuildingProtection(zone).into(),
                    PanelWarmthDemand::Comfort(zone).into(),
                    PanelWarmthDemand::HeatingZone(zone).into(),
                    HeatingSetPoint::HeatingZone(zone).into(),
                    HeatingAction::Radiator(radiator).into(),
                    HeatingReason::Radiator(radiator).into(),
                    ValveOpening::Target(radiator).into(),
                ];
                let result = ctx.calculate_state_data(&ids, t!(1 hours), false);
                let snapshot = StateSnapshot::new(result);
                assert_eq!(
                    snapshot.try_get(HeatingScenario::HeatingZone(zone))?.value,
                    Scenario::LivingRoom(LivingRoomScenario::Daytime)
                );
                assert_eq!(
                    snapshot.try_get(ValveOpening::Target(radiator))?.value,
                    Percent(expected.unwrap_or(0.0))
                );
                let rules = RuleEvaluationContext::new(snapshot, vec![]);
                let decision =
                    decide(&target, &plan.rules, &rules)?.ok_or_else(|| anyhow::anyhow!("No heating command"))?;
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
async fn a_new_reason_does_not_reset_the_opening_or_action_timestamp() -> anyhow::Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
    let radiator = Radiator::LivingRoomBig;
    let zone = radiator.heating_zone();
    let target = ValveOpening::Target(radiator);
    let action = HeatingAction::Radiator(radiator);
    let reason = HeatingReason::Radiator(radiator);
    let start = DateTime::from_static_iso("2026-01-01T14:00:00Z");
    let mut previous = StateCalculationResult::default();
    for (time, expected) in [
        (start, RadiatorReason::Observing),
        (start + t!(11 minutes), RadiatorReason::InBand),
    ] {
        previous = time
            .eval_timeshifted(async {
                let ctx = StateCalculationContext::new(devices.clone(), triggers.clone(), previous);
                for value in [
                    HomeStateValue::HeatingControlMode(HeatingControlMode::HeatingZone(zone), ControlMode::Auto),
                    HomeStateValue::HeatingScenario(
                        HeatingScenario::HeatingZone(zone),
                        Scenario::LivingRoom(LivingRoomScenario::Daytime),
                    ),
                    HomeStateValue::Temperature(zone.room_temperature(), C(18.5)),
                    HomeStateValue::Temperature(radiator.surface_temperature(), C(20.0)),
                    HomeStateValue::HeatingActive(HeatingActive::Radiator(radiator), true),
                    HomeStateValue::ValveOpening(ValveOpening::Configured(radiator), Percent(20.0)),
                ] {
                    ctx.current
                        .insert(HomeStateId::from(&value), DataPoint::new(value, start));
                }
                ctx.calculate_state_data(&[reason.into(), target.into(), action.into()], t!(1 hours), false)
            })
            .await;
        let snapshot = StateSnapshot::new(&previous);
        assert_point(snapshot.try_get(reason)?, expected, time);
        assert_point(snapshot.try_get(action)?, RadiatorAction::Hold, start);
        assert_point(snapshot.try_get(target)?, Percent(20.0), start);
    }
    Ok(())
}

#[tokio::test]
async fn parallel_decisions_share_the_zone_but_not_the_radiator_response() -> anyhow::Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
    let ctx = StateCalculationContext::new(devices, triggers, StateCalculationResult::default());
    let cold = Radiator::LivingRoomBig;
    let hot = Radiator::LivingRoomSmall;
    let zone = cold.heating_zone();
    for value in [
        HomeStateValue::HeatingControlMode(HeatingControlMode::HeatingZone(zone), ControlMode::Auto),
        HomeStateValue::HeatingSetPoint(HeatingSetPoint::HeatingZone(zone), Range::new(C(18.0), C(19.0))),
        HomeStateValue::PanelWarmthDemand(PanelWarmthDemand::HeatingZone(zone), PanelWarmth::None),
        HomeStateValue::Temperature(zone.room_temperature(), C(17.5)),
        HomeStateValue::Temperature(cold.surface_temperature(), C(18.0)),
        HomeStateValue::Temperature(hot.surface_temperature(), C(40.0)),
        HomeStateValue::HeatingActive(HeatingActive::Radiator(cold), false),
        HomeStateValue::ValveOpening(ValveOpening::BarelyWarm(cold), Percent(15.0)),
    ] {
        ctx.current
            .insert(HomeStateId::from(&value), DataPoint::new(value, t!(30 minutes ago)));
    }
    let ids = [
        HeatingAction::Radiator(cold).into(),
        HeatingReason::Radiator(hot).into(),
        ValveOpening::Target(cold).into(),
        ValveOpening::Target(hot).into(),
        HeatingReason::Radiator(cold).into(),
        HeatingAction::Radiator(hot).into(),
    ];
    let snapshot = StateSnapshot::new(ctx.calculate_state_data(&ids, t!(1 hours), true));
    for (radiator, opening, action, reason) in [
        (cold, 15.0, RadiatorAction::Start, RadiatorReason::LowerBound),
        (hot, 0.0, RadiatorAction::Stop, RadiatorReason::Cooldown),
    ] {
        assert_eq!(snapshot.try_get(ValveOpening::Target(radiator))?.value, Percent(opening));
        assert_eq!(snapshot.try_get(HeatingAction::Radiator(radiator))?.value, action);
        assert_eq!(snapshot.try_get(HeatingReason::Radiator(radiator))?.value, reason);
    }
    Ok(())
}

#[tokio::test]
async fn manual_override_with_the_same_air_target_changes_only_panel_demand() -> anyhow::Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
    let zone = Radiator::LivingRoomBig.heating_zone();
    let air = HeatingSetPoint::HeatingZone(zone);
    let warmth = PanelWarmthDemand::HeatingZone(zone);
    let comfort = PanelWarmthDemand::Comfort(zone);
    let start = DateTime::from_static_iso("2026-01-01T14:00:00Z");
    let manual = ControlMode::Manual {
        temperature: C(20.0),
        trigger_id: 7_i64.into(),
    };
    let mut previous = StateCalculationResult::default();
    for (time, mode, expected) in [
        (start, ControlMode::Auto, PanelWarmth::Sustained),
        (start + t!(5 minutes), manual, PanelWarmth::None),
    ] {
        previous = time
            .eval_timeshifted(async {
                let ctx = StateCalculationContext::new(devices.clone(), triggers.clone(), previous);
                for value in [
                    HomeStateValue::HeatingControlMode(HeatingControlMode::HeatingZone(zone), mode),
                    HomeStateValue::HeatingScenario(
                        HeatingScenario::HeatingZone(zone),
                        Scenario::LivingRoom(LivingRoomScenario::Couch),
                    ),
                ] {
                    ctx.current
                        .insert(HomeStateId::from(&value), DataPoint::new(value, time));
                }
                ctx.calculate_state_data(&[warmth.into(), air.into(), comfort.into()], t!(1 hours), false)
            })
            .await;
        let snapshot = StateSnapshot::new(&previous);
        assert_point(snapshot.try_get(air)?, Range::new(C(19.6), C(20.0)), start);
        assert_point(snapshot.try_get(warmth)?, expected, time);
        assert_point(snapshot.try_get(comfort)?, PanelWarmth::Sustained, start);
    }
    Ok(())
}

#[tokio::test]
async fn off_retains_the_seasonal_target_and_manual_needs_no_automatic_inputs() -> anyhow::Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
    let zone = Radiator::LivingRoomBig.heating_zone();
    DateTime::from_static_iso("2026-07-01T12:00:00Z")
        .eval_timeshifted(async {
            for (mode, expected) in [
                (
                    ControlMode::Off {
                        trigger_id: 1_i64.into(),
                    },
                    Range::new(C(14.6), C(15.0)),
                ),
                (
                    ControlMode::Manual {
                        temperature: C(21.0),
                        trigger_id: 2_i64.into(),
                    },
                    Range::new(C(20.6), C(21.0)),
                ),
            ] {
                let ctx =
                    StateCalculationContext::new(devices.clone(), triggers.clone(), StateCalculationResult::default());
                if matches!(mode, ControlMode::Off { .. }) {
                    let scenario = HeatingScenario::HeatingZone(zone);
                    ctx.current.insert(
                        scenario.into(),
                        DataPoint::new(
                            HomeStateValue::HeatingScenario(scenario, Scenario::LivingRoom(LivingRoomScenario::Couch)),
                            t!(now),
                        ),
                    );
                }
                let control = HeatingControlMode::HeatingZone(zone);
                ctx.current.insert(
                    control.into(),
                    DataPoint::new(HomeStateValue::HeatingControlMode(control, mode), t!(now)),
                );
                assert_eq!(ctx.get(HeatingSetPoint::HeatingZone(zone)).map(|dp| dp.value), Some(expected));
                assert_eq!(
                    ctx.get(PanelWarmthDemand::HeatingZone(zone)).map(|dp| dp.value),
                    Some(PanelWarmth::None)
                );
            }
        })
        .await;
    Ok(())
}

#[tokio::test]
async fn bedroom_warms_for_bed_but_does_not_restart_for_a_recovering_corner() -> anyhow::Result<()> {
    use crate::{
        core::domain::Room,
        home_state::{BedroomScenario, DewPoint, DewPointMargin, MoistureExposure, Resident, RiskOfMould, Temperature},
    };
    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
    let radiator = Radiator::Bedroom;
    let zone = radiator.heating_zone();
    let margin = DewPointMargin::BedroomCorner;
    let exposure = MoistureExposure::BedroomCorner;
    let reason_id = HeatingReason::Radiator(radiator);
    let scenario = HeatingScenario::HeatingZone(zone);
    let now = DateTime::from_static_iso("2026-12-27T12:00:00Z");
    for (time, usage, room, dew, reason) in [
        (t!(23:00), BedroomScenario::PreparingForBed, 17.7, 11.0, RadiatorReason::Bedtime),
        (t!(12:00), BedroomScenario::Daytime, 16.6, 10.6, RadiatorReason::InBand),
        (t!(12:00), BedroomScenario::Daytime, 16.6, 12.0, RadiatorReason::LowerBound),
    ] {
        now.at(time)
            .eval_timeshifted(async {
                let history = DataFrame::new([DataPoint::new(
                    HomeStateValue::DewPointMargin(margin, C(2.0)),
                    t!(10 hours ago),
                )]);
                let previous = StateCalculationResult::new(t!(10 hours ago), [(margin.into(), history)].into());
                let ctx = StateCalculationContext::new(devices.clone(), triggers.clone(), previous);
                for value in [
                    HomeStateValue::Ventilation(Ventilation::Room(zone.room_with_window()), false),
                    HomeStateValue::Presence(Presence::AtHomeDennis, true),
                    HomeStateValue::Presence(Presence::AtHomeSabine, false),
                    HomeStateValue::Resident(Resident::AnyoneSleeping, false),
                    HomeStateValue::Resident(Resident::PreparingForSleep, usage == BedroomScenario::PreparingForBed),
                    HomeStateValue::Temperature(Temperature::Outside, C(5.0)),
                    HomeStateValue::Temperature(zone.room_temperature(), C(room)),
                    HomeStateValue::DewPoint(DewPoint::Room(Room::Bedroom), C(dew)),
                    HomeStateValue::Temperature(radiator.surface_temperature(), C(18.0)),
                    HomeStateValue::HeatingActive(HeatingActive::Radiator(radiator), false),
                ] {
                    ctx.current
                        .insert(HomeStateId::from(&value), DataPoint::new(value, t!(30 minutes ago)));
                }
                let ids = [
                    scenario.into(),
                    exposure.into(),
                    RiskOfMould::Bedroom.into(),
                    reason_id.into(),
                ];
                let snapshot = StateSnapshot::new(ctx.calculate_state_data(&ids, t!(25 hours), false));
                assert_eq!(snapshot.try_get(scenario)?.value, Scenario::Bedroom(usage));
                assert_eq!(snapshot.try_get(exposure)?.value, t!(10 hours));
                assert!(snapshot.try_get(RiskOfMould::Bedroom)?.value);
                assert_eq!(snapshot.try_get(reason_id)?.value, reason);
                Ok::<_, anyhow::Error>(())
            })
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn temperature_change_reads_history_before_retention_and_commit() -> anyhow::Result<()> {
    use crate::home_state::{Temperature, TemperatureChange};

    let (_file, db) = crate::test_support::test_database()?;
    let (devices, triggers) = clients(db)?;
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
