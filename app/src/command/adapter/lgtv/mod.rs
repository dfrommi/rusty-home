use crate::client::LgTvClient;

use super::metrics::{CommandMetric, CommandTargetSystem};

pub struct LgTvCommandExecutor {
    client: LgTvClient,
}

impl LgTvCommandExecutor {
    pub fn new(client: LgTvClient) -> Self {
        Self { client }
    }

    pub async fn set_energy_saving(&self, on: bool) -> anyhow::Result<()> {
        self.client.set_energy_saving(on).await?;

        CommandMetric::Executed {
            device_id: "lgtv".to_string(),
            system: CommandTargetSystem::LGTV,
        }
        .record();

        Ok(())
    }

    pub async fn set_piccap_power(&self, on: bool) -> anyhow::Result<()> {
        self.client.set_piccap_power(on).await?;

        CommandMetric::Executed {
            device_id: "lgtv".to_string(),
            system: CommandTargetSystem::LGTV,
        }
        .record();

        Ok(())
    }
}
