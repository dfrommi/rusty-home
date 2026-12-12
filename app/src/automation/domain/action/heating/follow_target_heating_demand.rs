use crate::{
    command::{HeatingTargetState, SetHeating},
    core::domain::Radiator,
    core::unit::Percent,
    home_state::{HeatingMode, SetPoint, TargetHeatingActive, TargetHeatingDemand, TargetHeatingMode},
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
        let active = ctx.current(TargetHeatingActive::Radiator(self.radiator))?;
        let target_state = if active {
            let demand = ctx.current(TargetHeatingDemand::ControlAndObserve(self.radiator))?;
            if demand > Percent(0.0) {
                HeatingTargetState::Heat {
                    target_temperature: ctx.current(SetPoint::Target(self.radiator))?,
                    demand,
                }
            } else {
                HeatingTargetState::Off
            }
        } else {
            HeatingTargetState::Off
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
            unit::DegreeCelsius,
        },
        home_state::{HomeStateId, HomeStateValue, StateCalculationResult, StateSnapshot},
        t,
    };

    fn context(active: bool, demand: Option<f64>) -> RuleEvaluationContext {
        let radiator = Radiator::Kitchen;
        let mut values = vec![
            HomeStateValue::TargetHeatingActive(TargetHeatingActive::Radiator(radiator), active),
            HomeStateValue::TargetHeatingMode(TargetHeatingMode::from_radiator(radiator), HeatingMode::Comfort),
        ];
        if let Some(demand) = demand {
            values.push(HomeStateValue::SetPoint(
                SetPoint::Target(radiator),
                Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
            ));
            values.push(HomeStateValue::TargetHeatingDemand(
                TargetHeatingDemand::ControlAndObserve(radiator),
                Percent(demand),
            ));
        }
        let data = values
            .into_iter()
            .map(|value| (HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, t!(now))])))
            .collect();
        RuleEvaluationContext::new(StateSnapshot::new(StateCalculationResult::new(t!(now), data)), vec![])
    }

    #[test]
    fn active_cycle_sends_the_full_band_and_opening() -> anyhow::Result<()> {
        let rule = FollowTargetHeatingDemand::new(Radiator::Kitchen);
        let RuleResult::Execute(Command::SetHeating(command)) = rule.evaluate(&context(true, Some(12.0)))? else {
            anyhow::bail!("Expected a heating command");
        };
        assert_eq!(
            command.target_state,
            HeatingTargetState::Heat {
                target_temperature: Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
                demand: Percent(12.0),
            }
        );
        Ok(())
    }

    #[test]
    fn idle_cycle_or_zero_demand_turns_off_without_requesting_heat() -> anyhow::Result<()> {
        let rule = FollowTargetHeatingDemand::new(Radiator::Kitchen);
        for (active, demand) in [(false, None), (false, Some(12.0)), (true, Some(0.0))] {
            assert!(matches!(
                rule.evaluate(&context(active, demand))?,
                RuleResult::Execute(Command::SetHeating(SetHeating {
                    target_state: HeatingTargetState::Off,
                    ..
                }))
            ));
        }
        Ok(())
    }
}
