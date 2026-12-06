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

    pub async fn set_heating(&self, command: &SetHeating) -> anyhow::Result<()> {
        let target = match &command.target_state {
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
        };

        self.client.set_target(command.device, target).await
    }
}
