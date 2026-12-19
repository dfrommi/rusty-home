use super::metrics::{CommandMetric, CommandTargetSystem};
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

        CommandMetric::Executed {
            device_id: device_id.to_string(),
            system: CommandTargetSystem::Tasmota,
        }
        .record();

        Ok(())
    }
}
