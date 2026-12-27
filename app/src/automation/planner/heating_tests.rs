//! Exercise the real resource plan, including priority over calculated demand.
use super::*;
use crate::{
    automation::resource_plans,
    command::{HeatingTargetState, SetHeatingTarget},
    core::{
        domain::Radiator,
        range::Range,
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
        unit::{DegreeCelsius as C, Percent},
    },
    home_state::{
        ControlMode, HeatingControlMode, HeatingSetPoint, HomeStateId, HomeStateValue, PanelWarmth, PanelWarmthDemand,
        StateCalculationResult, ValveOpening, Ventilation,
    },
    t,
    trigger::{HeatingRequest, UserTrigger, UserTriggerExecution},
};

fn plan(
    mode: ControlMode,
    ventilating: bool,
    since: DateTime,
    triggers: Vec<UserTriggerExecution>,
) -> Result<(HeatingTargetState, Option<UserTriggerId>)> {
    let radiator = Radiator::LivingRoomBig;
    let zone = radiator.heating_zone();
    let target = CommandTarget::from(SetHeatingTarget { device: radiator });
    let plan = resource_plans().into_iter().find(|p| p.target == target).unwrap();
    let air = Range::new(C(19.6), C(20.0));
    let values = [
        HomeStateValue::Ventilation(Ventilation::Room(zone.room_with_window()), ventilating),
        HomeStateValue::HeatingControlMode(HeatingControlMode::HeatingZone(zone), mode),
        HomeStateValue::PanelWarmthDemand(PanelWarmthDemand::HeatingZone(zone), PanelWarmth::Sustained),
        HomeStateValue::HeatingSetPoint(HeatingSetPoint::HeatingZone(zone), air),
        HomeStateValue::ValveOpening(ValveOpening::Target(radiator), Percent(12.0)),
    ];
    let data = values
        .into_iter()
        .map(|value| (HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, since)])))
        .collect();
    let ctx = RuleEvaluationContext::new(StateSnapshot::new(StateCalculationResult::new(t!(now), data)), triggers);
    let decision = decide(&target, &plan.rules, &ctx)?.ok_or_else(|| anyhow::anyhow!("No heating command"))?;
    let Command::SetHeating(command) = decision.command else {
        anyhow::bail!("Expected heating command")
    };
    assert_eq!(command.device, radiator);
    Ok((command.target_state, decision.trigger_id))
}

#[test]
fn ventilation_blocks_even_a_start_and_warmth_resumes_after_five_minutes() -> Result<()> {
    let off = (HeatingTargetState::Off, None);
    assert_eq!(plan(ControlMode::Auto, true, t!(30 minutes ago), vec![])?, off);
    assert_eq!(plan(ControlMode::Auto, false, t!(4 minutes ago), vec![])?, off);
    assert_eq!(
        plan(ControlMode::Auto, false, t!(6 minutes ago), vec![])?,
        (
            HeatingTargetState::Heat {
                target_temperature: Range::new(C(19.6), C(20.0)),
                demand: Percent(12.0),
            },
            None
        )
    );
    Ok(())
}

#[test]
fn only_the_matching_newer_request_bypasses_ventilation_and_keeps_its_id() -> Result<()> {
    let since = t!(5 minutes ago);
    let id = UserTriggerId::from(2);
    let mode = ControlMode::Manual {
        temperature: C(20.0),
        trigger_id: id.clone(),
    };
    for (trigger_id, timestamp, bypass) in [
        (1, t!(1 minutes ago), false),
        (2, since, false),
        (2, t!(1 minutes ago), true),
    ] {
        let trigger = UserTriggerExecution {
            id: trigger_id.into(),
            timestamp,
            active_from: None,
            active_until: None,
            trigger: UserTrigger::Heating {
                zone: Radiator::LivingRoomBig.heating_zone(),
                request: HeatingRequest::Heat(C(20.0)),
            },
        };
        let (target, user) = plan(mode.clone(), true, since, vec![trigger])?;
        assert_eq!(matches!(target, HeatingTargetState::Heat { .. }), bypass);
        assert_eq!(user, bypass.then(|| id.clone()));
    }
    Ok(())
}

#[test]
fn explicit_off_overrides_a_retained_start_and_keeps_the_trigger() -> Result<()> {
    let id = UserTriggerId::from(1);
    let mode = ControlMode::Off { trigger_id: id.clone() };
    assert_eq!(
        plan(mode, false, t!(30 minutes ago), vec![])?,
        (HeatingTargetState::Off, Some(id))
    );
    Ok(())
}
