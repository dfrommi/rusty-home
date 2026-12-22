mod accessory;
mod hap;
mod runtime;

use infrastructure::EventListener;
use serde::Deserialize;
use serde_json::Value;

use self::{
    accessory::HomekitRegistry,
    hap::{HomekitCharacteristic, HomekitService},
    runtime::HomekitRunner,
};
use crate::{
    Infrastructure,
    home_state::{HomeStateClient, HomeStateValue},
    trigger::TriggerClient,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HomekitTarget {
    pub name: String,
    pub service: HomekitService,
    pub characteristic: HomekitCharacteristic,
}

impl HomekitTarget {
    fn new(name: String, service: HomekitService, characteristic: HomekitCharacteristic) -> Self {
        Self {
            name,
            service,
            characteristic,
        }
    }

    pub fn into_config(self) -> HomekitTargetConfig {
        HomekitTargetConfig {
            target: self,
            config: None,
        }
    }

    pub fn with_config(self, config: Value) -> HomekitTargetConfig {
        HomekitTargetConfig {
            target: self,
            config: Some(config),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HomekitTargetConfig {
    pub target: HomekitTarget,
    pub config: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct HomekitEvent {
    pub target: HomekitTarget,
    pub value: serde_json::Value,
}

#[derive(Clone, Deserialize, Debug)]
pub struct Homekit {
    pub base_topic: String,
}

impl Homekit {
    #[allow(clippy::expect_used)]
    pub async fn new_runner(
        &self,
        infrastructure: &Infrastructure,
        trigger_client: TriggerClient,
        state_change_rx: EventListener<HomeStateValue>,
        home_state: HomeStateClient,
    ) -> HomekitRunner {
        let mqtt_receiver = infrastructure
            .mqtt_client
            .subscribe_all(&self.base_topic, &["from/set", "from/response"])
            .await
            .expect("Error subscribing to MQTT topic");

        HomekitRunner::new(
            HomekitRegistry::default(),
            state_change_rx,
            home_state,
            infrastructure.mqtt_client.sender(&self.base_topic),
            mqtt_receiver,
            trigger_client,
        )
    }
}
