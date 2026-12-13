use crate::{
    acl::thermostat::{ThermostatClient, ThermostatTarget, ThermostatUpdate},
    command::{CommandExecutionResult, HeatingTargetState, SetHeating},
};

pub struct ThermostatCommandExecutor {
    client: ThermostatClient,
}

impl ThermostatCommandExecutor {
    pub fn new(client: ThermostatClient) -> Self {
        Self { client }
    }

    pub async fn is_reflected(&self, command: &SetHeating) -> anyhow::Result<bool> {
        self.client
            .is_reflected(command.device, &thermostat_target(command))
            .await
    }

    pub async fn set_heating(&self, command: &SetHeating) -> anyhow::Result<CommandExecutionResult> {
        let update = self
            .client
            .set_target(command.device, thermostat_target(command))
            .await?;
        Ok(match update {
            ThermostatUpdate::Sent => CommandExecutionResult::Executed,
            ThermostatUpdate::AlreadyReflected => CommandExecutionResult::AlreadyReflected,
        })
    }
}

fn thermostat_target(command: &SetHeating) -> ThermostatTarget {
    match &command.target_state {
        HeatingTargetState::Off => ThermostatTarget::Off,
        HeatingTargetState::Heat {
            target_temperature,
            demand,
        } => ThermostatTarget::Heat {
            target_temperature: target_temperature.clone(),
            demand: *demand,
        },
    }
}
