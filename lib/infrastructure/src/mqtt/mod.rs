mod client;
mod receiver;
mod sender;
mod topic;

pub use client::Mqtt;
pub use receiver::{MqttInMessage, MqttSubscription};
pub use sender::MqttSender;

use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct MqttConfig {
    host: String,
    port: u16,
    client_id: String,
}

impl MqttConfig {
    pub async fn new_client(&self) -> anyhow::Result<Mqtt> {
        let mqtt = Mqtt::new(&self.client_id).await;
        mqtt.connect(&self.host, self.port).await?;
        Ok(mqtt)
    }
}
