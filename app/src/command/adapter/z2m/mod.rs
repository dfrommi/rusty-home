use super::metrics::{CommandTargetSystem, record_command_execution};
use crate::client::Z2mClient;

pub struct Z2mCommandExecutor {
    client: Z2mClient,
}

impl Z2mCommandExecutor {
    pub fn new(client: Z2mClient) -> Self {
        Self { client }
    }

    fn record_executed(&self, device_id: &str) {
        record_command_execution(CommandTargetSystem::Z2M, device_id);
    }

    pub async fn set_power(&self, device_id: &str, power_on: bool) -> anyhow::Result<()> {
        self.client.set_power(device_id, power_on).await?;
        self.record_executed(device_id);
        Ok(())
    }
}
