use r#macro::Id;

use super::{Rule, RuleEvaluationContext, RuleResult};
use crate::{
    command::{HeatingTargetState, SetHeating},
    core::{domain::Radiator, unit::Percent},
    home_state::{ControlMode, HeatingControlMode, HeatingSetPoint, ValveOpening},
};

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
        let zone = self.radiator.heating_zone();
        let mode = ctx.current(HeatingControlMode::HeatingZone(zone))?;
        let target_state = if matches!(mode, ControlMode::Off { .. }) {
            HeatingTargetState::Off
        } else {
            let opening = ctx.current(ValveOpening::Target(self.radiator))?;
            tracing::debug!(radiator=%self.radiator, %opening, "Following radiator target");
            if opening > Percent(0.0) {
                HeatingTargetState::Heat {
                    target_temperature: ctx.current(HeatingSetPoint::HeatingZone(zone))?,
                    demand: opening,
                }
            } else {
                HeatingTargetState::Off
            }
        };
        let command = SetHeating {
            device: self.radiator,
            target_state,
        }
        .into();
        Ok(match mode {
            ControlMode::Manual { trigger_id, .. } | ControlMode::Off { trigger_id } => {
                RuleResult::ExecuteTrigger(command, trigger_id)
            }
            ControlMode::Auto => RuleResult::Execute(command),
        })
    }
}
