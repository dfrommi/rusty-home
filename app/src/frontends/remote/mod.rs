mod adapter;
mod service;

use std::sync::Arc;

use crate::client::{HomeAssistantClient, Z2mClient};

use crate::trigger::TriggerClient;

pub struct RemoteModule {
    service: Arc<service::RemoteService>,
    z2m_ds: adapter::z2m::Z2mRemoteIncomingDataSource,
    ha_ds: adapter::homeassistant::HomeAssistantRemoteIncomingDataSource,
}

impl RemoteModule {
    pub async fn new(z2m: &Z2mClient, ha: &HomeAssistantClient, trigger_client: TriggerClient) -> anyhow::Result<Self> {
        let z2m_ds = adapter::z2m::Z2mRemoteIncomingDataSource::new(z2m).await?;
        let ha_ds = adapter::homeassistant::HomeAssistantRemoteIncomingDataSource::new(ha).await?;
        let service = Arc::new(service::RemoteService::new(trigger_client));

        Ok(Self { service, z2m_ds, ha_ds })
    }

    pub async fn run(mut self) {
        loop {
            let (source, triggers) = tokio::select! {
                triggers = self.z2m_ds.recv_multi() => ("Z2M", triggers),
                triggers = self.ha_ds.recv_multi() => ("Home Assistant", triggers),
            };

            match triggers {
                Some(triggers) => {
                    for trigger in triggers {
                        self.service.handle_remote_trigger(trigger);
                    }
                }
                None => {
                    tracing::error!("Remote {} incoming source closed", source);
                    return;
                }
            }
        }
    }
}
