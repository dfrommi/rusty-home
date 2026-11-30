use crate::{
    command::{HeatingTargetState, SetHeating},
    core::domain::Radiator,
    core::unit::DegreeCelsius,
    home_state::{HeatingEnabled, HeatingMode, SetPoint, TargetHeatingDemand, TargetHeatingMode},
};
use r#macro::Id;

use super::{Rule, RuleEvaluationContext, RuleResult};

#[derive(Debug, Clone, Id)]
pub struct FollowTargetHeatingDemand {
    radiator: Radiator,
}

impl FollowTargetHeatingDemand {
    pub fn new(radiator: Radiator) -> Self {
        Self { radiator }
    }
}

impl Rule for FollowTargetHeatingDemand {
    fn evaluate(&self, ctx: &RuleEvaluationContext) -> anyhow::Result<RuleResult> {
        let setpoints = ctx.current(SetPoint::Target(self.radiator))?;
        let demand = ctx.current(TargetHeatingDemand::ControlAndObserve(self.radiator))?;
        let target_state = if setpoints.contains(&DegreeCelsius(0.0)) {
            HeatingTargetState::Off
        } else {
            HeatingTargetState::Heat {
                target_temperature: setpoints,
                demand,
                start_heating: !ctx.current(HeatingEnabled::Radiator(self.radiator))?,
            }
        };

        let command = SetHeating {
            device: self.radiator,
            target_state,
        };

        let zone = self.radiator.heating_zone();
        let mode = ctx.current(TargetHeatingMode::HeatingZone(zone))?;

        if let HeatingMode::Manual(_, trigger_id) = mode {
            tracing::info!("Manual mode active; applying target heating demand");
            Ok(RuleResult::ExecuteTrigger(command.into(), trigger_id))
        } else {
            tracing::info!("Applying target heating demand");
            Ok(RuleResult::Execute(command.into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        command::Command,
        core::{
            range::Range,
            timeseries::{DataFrame, DataPoint},
            unit::Percent,
        },
        home_state::{HomeStateId, HomeStateValue, StateCalculationResult, StateSnapshot},
        t,
    };

    fn context(setpoints: Range<DegreeCelsius>, enabled: Option<bool>) -> RuleEvaluationContext {
        let radiator = Radiator::Kitchen;
        let mut values = vec![
            HomeStateValue::SetPoint(SetPoint::Target(radiator), setpoints),
            HomeStateValue::TargetHeatingDemand(TargetHeatingDemand::ControlAndObserve(radiator), Percent(12.0)),
            HomeStateValue::TargetHeatingMode(TargetHeatingMode::from_radiator(radiator), HeatingMode::Comfort),
        ];
        if let Some(enabled) = enabled {
            values.push(HomeStateValue::HeatingEnabled(HeatingEnabled::Radiator(radiator), enabled));
        }
        let data = values
            .into_iter()
            .map(|value| (HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, t!(now))])))
            .collect();
        RuleEvaluationContext::new(StateSnapshot::new(StateCalculationResult::new(t!(now), data)), vec![])
    }

    #[test]
    fn start_request_stops_once_received_feedback_confirms_heating_is_enabled() -> anyhow::Result<()> {
        let rule = FollowTargetHeatingDemand::new(Radiator::Kitchen);
        let setpoints = Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0));
        for enabled in [false, true, false] {
            let result = rule.evaluate(&context(setpoints.clone(), Some(enabled)))?;
            let RuleResult::Execute(Command::SetHeating(command)) = result else {
                anyhow::bail!("Expected a heating command");
            };
            assert_eq!(
                command.target_state,
                HeatingTargetState::Heat {
                    target_temperature: setpoints.clone(),
                    demand: Percent(12.0),
                    start_heating: !enabled,
                }
            );
        }
        Ok(())
    }

    #[test]
    fn off_does_not_need_enabled_feedback() -> anyhow::Result<()> {
        let rule = FollowTargetHeatingDemand::new(Radiator::Kitchen);
        let result = rule.evaluate(&context(Range::new(DegreeCelsius(0.0), DegreeCelsius(0.0)), None))?;
        assert!(matches!(
            result,
            RuleResult::Execute(Command::SetHeating(SetHeating {
                target_state: HeatingTargetState::Off,
                ..
            }))
        ));
        Ok(())
    }
}
