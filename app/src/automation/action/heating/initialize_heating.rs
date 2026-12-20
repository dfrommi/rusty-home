use super::{Rule, RuleEvaluationContext, RuleResult};
use crate::{
    core::domain::Radiator,
    home_state::{HeatingMode, HeatingPermitted, TargetHeatingMode},
};
use r#macro::Id;

#[derive(Debug, Clone, Id)]
pub enum InitializeHeating {
    OnModeChange(Radiator),
}

impl Rule for InitializeHeating {
    fn evaluate(&self, ctx: &RuleEvaluationContext) -> anyhow::Result<RuleResult> {
        let Self::OnModeChange(radiator) = *self;
        let mode = ctx.current_dp(TargetHeatingMode::from_radiator(radiator))?;
        let last_activation = ctx.last_activation(self);
        let eligible = match mode.value {
            HeatingMode::Comfort | HeatingMode::Manual { .. } => true,
            HeatingMode::Sleep => radiator == Radiator::Bedroom,
            HeatingMode::Off { .. } | HeatingMode::Away | HeatingMode::EnergySaving => false,
        };
        tracing::debug!(%radiator, mode = ?mode.value, mode_since = %mode.timestamp, ?last_activation, "Checking heating initialization for {radiator}");
        if !eligible {
            tracing::debug!(%radiator, "Skipping heating initialization: mode does not initialize this radiator");
            return Ok(RuleResult::Skip);
        }
        if last_activation.is_some_and(|last| last >= mode.timestamp) {
            tracing::debug!(%radiator, "Skipping heating initialization: mode already initialized");
            return Ok(RuleResult::Skip);
        }
        let permitted = ctx.current(HeatingPermitted::Radiator(radiator))?;
        tracing::debug!(%radiator, reason="initialization", permitted, "Applying first cycle decision");
        super::heating_command(ctx, radiator, mode.value, permitted)
    }
}
