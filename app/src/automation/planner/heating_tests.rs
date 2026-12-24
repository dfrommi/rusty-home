//! Tests heating rule priority and activation history across snapshots, without command dispatch.

use super::*;
use crate::{
    automation::resource_plans,
    command::{HeatingTargetState, SetHeatingTarget},
    core::{
        domain::Radiator,
        range::Range,
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
        unit::{DegreeCelsius, Percent},
    },
    home_state::{
        HeatingMode, HeatingPermitted, HeatingRequired, HeatingSetPoint, HomeStateId, HomeStateValue,
        StateCalculationResult, TargetHeatingMode, ValveOpening, Ventilation,
    },
    t,
};

struct HeatingRun {
    radiator: Radiator,
    mode: HeatingMode,
    since: DateTime,
    snapshot_time: DateTime,
    ventilating: bool,
    permitted: bool,
    opening: f64,
}

impl HeatingRun {
    fn idle(radiator: Radiator, mode: HeatingMode) -> Self {
        Self {
            radiator,
            mode,
            since: t!(10 minutes ago),
            snapshot_time: t!(5 minutes ago),
            ventilating: false,
            permitted: true,
            opening: 12.0,
        }
    }

    fn plan(&self, plans: &mut [ResourcePlan]) -> Result<(HeatingTargetState, Option<UserTriggerId>)> {
        let radiator = self.radiator;
        let target = CommandTarget::from(SetHeatingTarget { device: radiator });
        let plan = plans.iter_mut().find(|p| p.target == target).unwrap();
        let values = [
            HomeStateValue::Ventilation(
                Ventilation::Room(radiator.heating_zone().room_with_window()),
                self.ventilating,
            ),
            HomeStateValue::TargetHeatingMode(TargetHeatingMode::from_radiator(radiator), self.mode.clone()),
            HomeStateValue::HeatingPermitted(HeatingPermitted::Radiator(radiator), self.permitted),
            HomeStateValue::HeatingRequired(HeatingRequired::Radiator(radiator), false),
            HomeStateValue::HeatingSetPoint(
                HeatingSetPoint::HeatingZone(radiator.heating_zone()),
                Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
            ),
            HomeStateValue::ValveOpening(ValveOpening::Target(radiator), Percent(self.opening)),
        ];
        let data = values
            .into_iter()
            .map(|value| {
                let timestamp = if matches!(value, HomeStateValue::TargetHeatingMode(..)) {
                    self.since
                } else {
                    t!(30 minutes ago)
                };
                (HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, timestamp)]))
            })
            .collect();
        let snapshot = StateSnapshot::new(StateCalculationResult::new(self.snapshot_time, data));
        let ctx = RuleEvaluationContext::new(snapshot, vec![]);
        let decision = select_and_record(&target, &plan.rules, &ctx, &mut plan.history)?
            .ok_or_else(|| anyhow::anyhow!("No heating command"))?;
        let Command::SetHeating(command) = decision.command else {
            anyhow::bail!("Expected heating command")
        };
        assert_eq!(command.device, radiator);
        Ok((command.target_state, decision.trigger_id))
    }
}

#[test]
fn ventilation_defers_comfort_and_each_living_room_radiator_initializes_once() -> Result<()> {
    let mut plans = resource_plans();
    let mut run = HeatingRun::idle(Radiator::LivingRoomBig, HeatingMode::Comfort);
    run.ventilating = true;
    assert_eq!(run.plan(&mut plans)?.0, HeatingTargetState::Off);
    run.ventilating = false;
    for radiator in [Radiator::LivingRoomBig, Radiator::LivingRoomSmall] {
        run.radiator = radiator;
        assert!(matches!(
            run.plan(&mut plans)?.0,
            HeatingTargetState::Heat {
                demand: Percent(12.0),
                ..
            }
        ));
        assert_eq!(run.plan(&mut plans)?.0, HeatingTargetState::Off);
    }
    Ok(())
}

#[test]
fn initial_off_consumes_entry_even_if_heat_becomes_possible_later() -> Result<()> {
    for (permitted, opening) in [(false, 12.0), (true, 0.0)] {
        let mut plans = resource_plans();
        let mut run = HeatingRun::idle(Radiator::Kitchen, HeatingMode::Comfort);
        run.permitted = permitted;
        run.opening = opening;
        assert_eq!(run.plan(&mut plans)?.0, HeatingTargetState::Off);
        run.permitted = true;
        run.opening = 12.0;
        assert_eq!(run.plan(&mut plans)?.0, HeatingTargetState::Off);
    }
    Ok(())
}

#[test]
fn same_setpoint_new_manual_trigger_initializes_again_and_both_actions_keep_the_id() -> Result<()> {
    let mut plans = resource_plans();
    let mut run = HeatingRun::idle(Radiator::Kitchen, HeatingMode::Comfort);
    for id in [UserTriggerId::from(1), UserTriggerId::from(2)] {
        run.mode = HeatingMode::Manual {
            temperature: DegreeCelsius(20.0),
            trigger_id: id.clone(),
        };
        run.since = run.snapshot_time;
        let (target, trigger) = run.plan(&mut plans)?;
        assert!(matches!(target, HeatingTargetState::Heat { .. }));
        assert_eq!(trigger, Some(id.clone()));
        assert_eq!(run.plan(&mut plans)?, (HeatingTargetState::Off, Some(id)));
        run.snapshot_time = run.snapshot_time + t!(1 minutes);
    }
    Ok(())
}

#[test]
fn sleep_initializes_only_the_bedroom() -> Result<()> {
    for (radiator, mode) in [
        (Radiator::Kitchen, HeatingMode::Sleep),
        (Radiator::Bedroom, HeatingMode::Away),
        (Radiator::Bedroom, HeatingMode::EnergySaving),
    ] {
        assert_eq!(
            HeatingRun::idle(radiator, mode).plan(&mut resource_plans())?.0,
            HeatingTargetState::Off
        );
    }
    let run = HeatingRun::idle(Radiator::Bedroom, HeatingMode::Sleep);
    assert!(matches!(run.plan(&mut resource_plans())?.0, HeatingTargetState::Heat { .. }));
    Ok(())
}

#[test]
fn explicit_off_keeps_the_trigger_and_does_not_initialize_with_the_displayed_target() -> Result<()> {
    let id = UserTriggerId::from(1);
    let run = HeatingRun::idle(Radiator::Kitchen, HeatingMode::Off { trigger_id: id.clone() });
    assert_eq!(run.plan(&mut resource_plans())?, (HeatingTargetState::Off, Some(id)));
    Ok(())
}
