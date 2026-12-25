mod adapter;
mod service;

use std::sync::Arc;

use crate::client::Z2mClient;

use crate::trigger::TriggerClient;

pub struct RemoteModule {
    service: Arc<service::RemoteService>,
    z2m_ds: adapter::z2m::Z2mRemoteIncomingDataSource,
}

impl RemoteModule {
    pub async fn new(z2m: &Z2mClient, trigger_client: TriggerClient) -> anyhow::Result<Self> {
        let z2m_ds = adapter::z2m::Z2mRemoteIncomingDataSource::new(z2m).await?;
        let service = Arc::new(service::RemoteService::new(trigger_client));

        Ok(Self { service, z2m_ds })
    }

    pub async fn run(mut self) {
        while let Some(triggers) = self.z2m_ds.recv_multi().await {
            for trigger in triggers {
                self.service.handle_remote_trigger(trigger);
            }
        }
        tracing::error!("Remote Z2M incoming source closed");
    }
}
