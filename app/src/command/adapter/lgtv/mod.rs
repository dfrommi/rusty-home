use crate::client::LgTvClient;

use super::metrics::{CommandTargetSystem, record_command_execution};

pub struct LgTvCommandExecutor {
    client: LgTvClient,
}

impl LgTvCommandExecutor {
    pub fn new(client: LgTvClient) -> Self {
        Self { client }
    }

    pub async fn set_energy_saving(&self, on: bool) -> anyhow::Result<()> {
        self.client.set_energy_saving(on).await?;

        record_command_execution(CommandTargetSystem::LGTV, "lgtv");

        Ok(())
    }

    pub async fn set_piccap_power(&self, on: bool) -> anyhow::Result<()> {
        self.client.set_piccap_power(on).await?;

        record_command_execution(CommandTargetSystem::LGTV, "lgtv");

        Ok(())
    }
}
