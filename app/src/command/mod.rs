mod adapter;
mod client;
mod domain;

use crate::acl::thermostat::ThermostatClient;
pub use domain::*;

use crate::client::{HomeAssistantClient, LgTvClient, TasmotaClient, Z2mClient};
use adapter::{CommandDispatcher, CommandExecutionRepository};
pub use client::{CommandClient, CommandExecutionResult};

pub struct CommandModule {
    client: CommandClient,
}

impl CommandModule {
    pub fn new(
        db: infrastructure::SQLiteDatabase,
        tasmota: TasmotaClient,
        z2m: Z2mClient,
        lgtv: LgTvClient,
        ha_client: HomeAssistantClient,
        hue: crate::client::HueClient,
        nuki: &crate::settings::NukiSettings,
        epaper: &crate::settings::EpaperSettings,
        thermostat: ThermostatClient,
    ) -> anyhow::Result<Self> {
        let tasmota_executor = adapter::TasmotaCommandExecutor::new(tasmota);
        let ha_executor = adapter::HomeAssistantCommandExecutor::new(ha_client);
        let z2m_executor = adapter::Z2mCommandExecutor::new(z2m);
        let lgtv_executor = adapter::LgTvCommandExecutor::new(lgtv);
        let nuki_executor = adapter::NukiCommandExecutor::new(nuki);

        let thermostat_executor = adapter::ThermostatCommandExecutor::new(thermostat);
        let dispatcher = CommandDispatcher::new(
            tasmota_executor,
            z2m_executor,
            lgtv_executor,
            nuki_executor,
            ha_executor,
            hue,
            thermostat_executor,
            adapter::EpaperCommandExecutor::new(epaper)?,
        );
        Ok(Self {
            client: CommandClient::new(dispatcher, CommandExecutionRepository::new(db)?),
        })
    }

    pub fn client(&self) -> CommandClient {
        self.client.clone()
    }
}
