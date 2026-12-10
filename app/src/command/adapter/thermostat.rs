use crate::{
    acl::thermostat::{ThermostatClient, ThermostatTarget},
    command::{HeatingTargetState, SetHeating},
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

    pub async fn set_heating(&self, command: &SetHeating) -> anyhow::Result<()> {
        self.client.set_target(command.device, thermostat_target(command)).await
    }
}

fn thermostat_target(command: &SetHeating) -> ThermostatTarget {
    match &command.target_state {
        HeatingTargetState::Off => ThermostatTarget::Off,
        HeatingTargetState::Heat {
            target_temperature,
            demand,
            start_heating,
        } => ThermostatTarget::Heat {
            target_temperature: target_temperature.clone(),
            demand: *demand,
            start_heating: *start_heating,
        },
    }
}
