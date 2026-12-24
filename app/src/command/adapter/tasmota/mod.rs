use super::metrics::{CommandTargetSystem, record_command_execution};
use crate::client::TasmotaClient;

pub struct TasmotaCommandExecutor {
    client: TasmotaClient,
}

impl TasmotaCommandExecutor {
    pub fn new(client: TasmotaClient) -> Self {
        Self { client }
    }

    pub async fn set_power(&self, device_id: &str, power_on: bool) -> anyhow::Result<()> {
        self.client.set_power(device_id, power_on).await?;

        record_command_execution(CommandTargetSystem::Tasmota, device_id);

        Ok(())
    }
}
