use crate::{
    core::domain::Radiator,
    home_state::{HeatingRequired, TargetHeatingMode},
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
        let required = ctx.current(HeatingRequired::Radiator(self.radiator))?;
        let mode = ctx.current(TargetHeatingMode::from_radiator(self.radiator))?;
        tracing::debug!(radiator=%self.radiator, reason="normal_control", required, "Following heating requirement");
        super::heating_command(ctx, self.radiator, mode, required)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        command::{Command, HeatingTargetState, SetHeating},
        core::{
            range::Range,
            timeseries::{DataFrame, DataPoint},
            unit::{DegreeCelsius, Percent},
        },
        home_state::{
            HeatingMode, HeatingSetPoint, HomeStateId, HomeStateValue, StateCalculationResult, StateSnapshot,
            ValveOpening,
        },
        t,
    };

    fn context(active: bool, demand: Option<f64>) -> RuleEvaluationContext {
        let radiator = Radiator::Kitchen;
        let mut values = vec![
            HomeStateValue::HeatingRequired(HeatingRequired::Radiator(radiator), active),
            HomeStateValue::TargetHeatingMode(TargetHeatingMode::from_radiator(radiator), HeatingMode::Comfort),
        ];
        if let Some(demand) = demand {
            values.push(HomeStateValue::HeatingSetPoint(
                HeatingSetPoint::HeatingZone(radiator.heating_zone()),
                Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
            ));
            values.push(HomeStateValue::ValveOpening(ValveOpening::Target(radiator), Percent(demand)));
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
