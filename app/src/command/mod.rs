mod adapter;
mod domain;
mod service;

pub use domain::*;

use std::sync::Arc;

use adapter::CommandDispatcher;
use adapter::CommandExecutionRepository;
use infrastructure::Mqtt;
pub use service::CommandExecutionResult;
use service::CommandService;

use crate::{acl::thermostat::ThermostatClient, core::id::ExternalId, trigger::UserTriggerId};

pub struct CommandModule {
    service: Arc<CommandService>,
}

#[derive(Clone)]
pub struct CommandClient {
    service: Arc<CommandService>,
}

impl CommandModule {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mqtt_client: &mut Mqtt,
        tasmota_event_topic: &str,
        z2m_event_topic: &str,
        lgtv_base_topic: &str,
        ha_url: &str,
        ha_token: &str,
        nuki_url: &str,
        nuki_token: &str,
        thermostat: ThermostatClient,
    ) -> Self {
        let tasmota_executor = adapter::TasmotaCommandExecutor::new(mqtt_client.sender(tasmota_event_topic));
        let ha_executor = adapter::HomeAssistantCommandExecutor::new(ha_url, ha_token);
        let z2m_executor = adapter::Z2mCommandExecutor::new(mqtt_client.sender(z2m_event_topic));
        let lgtv_executor = adapter::LgTvCommandExecutor::new(mqtt_client.sender(lgtv_base_topic));
        let nuki_executor = adapter::NukiCommandExecutor::new(nuki_url, nuki_token);

        let thermostat_executor = adapter::ThermostatCommandExecutor::new(thermostat);
        let dispatcher = CommandDispatcher::new(
            tasmota_executor,
            z2m_executor,
            lgtv_executor,
            nuki_executor,
            ha_executor,
            thermostat_executor,
        );
        let service = Arc::new(CommandService::new(dispatcher, CommandExecutionRepository::default()));

        Self { service }
    }

    pub fn client(&self) -> CommandClient {
        CommandClient {
            service: self.service.clone(),
        }
    }
}

impl CommandClient {
    pub async fn execute(
        &self,
        command: Command,
        source: ExternalId,
        user_trigger_id: Option<UserTriggerId>,
        snapshot: &crate::home_state::StateSnapshot,
    ) -> anyhow::Result<CommandExecutionResult> {
        self.service
            .execute_command(command, source, user_trigger_id, snapshot)
            .await
    }
}
