mod auto_turn_off;
mod follow_target_heating_demand;
mod initialize_heating;
mod pause_heating_for_ventilation;

pub use auto_turn_off::AutoTurnOff;
pub use follow_target_heating_demand::FollowTargetHeatingDemand;
pub use initialize_heating::InitializeHeating;
pub use pause_heating_for_ventilation::PauseHeatingForVentilation;

use super::*;

use crate::{
    command::{HeatingTargetState, SetHeating},
    core::{domain::Radiator, unit::Percent},
    home_state::{HeatingMode, HeatingSetPoint, ValveOpening},
};

fn heating_command(
    ctx: &RuleEvaluationContext,
    radiator: Radiator,
    mode: HeatingMode,
    request_heat: bool,
) -> anyhow::Result<RuleResult> {
    let target_state = if request_heat {
        let opening = ctx.current(ValveOpening::Target(radiator))?;
        if opening > Percent(0.0) {
            HeatingTargetState::Heat {
                target_temperature: ctx.current(HeatingSetPoint::HeatingZone(radiator.heating_zone()))?,
                demand: opening,
            }
        } else {
            HeatingTargetState::Off
        }
    } else {
        HeatingTargetState::Off
    };

    tracing::debug!(%radiator, ?mode, request_heat, %target_state, "Selected heating target");
    let command = SetHeating {
        device: radiator,
        target_state,
    };

    if let HeatingMode::Manual { trigger_id, .. } | HeatingMode::Off { trigger_id } = mode {
        tracing::info!("Heating override active; applying target heating demand");
        Ok(RuleResult::ExecuteTrigger(command.into(), trigger_id))
    } else {
        tracing::info!("Applying target heating demand");
        Ok(RuleResult::Execute(command.into()))
    }
}
