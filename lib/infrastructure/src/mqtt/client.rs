use std::{
    hash::{DefaultHasher, Hash, Hasher},
    time::Duration,
};

use mqtt5::{ConnectOptions, MqttClient, QoS, SubscribeOptions};
use tokio::sync::mpsc;

use super::{MqttInMessage, MqttSender, MqttSubscription, topic};

// Identical filters replace each other at the broker and must share an ID.
fn subscription_id(filter: &str) -> u32 {
    const MAX_ID: u64 = (1 << 28) - 1; // MQTT variable byte integer, zero excluded.
    let mut hasher = DefaultHasher::new();
    filter.hash(&mut hasher);
    (hasher.finish() % MAX_ID + 1) as u32
}

#[derive(Clone)]
pub struct Mqtt {
    client: MqttClient,
}

impl Mqtt {
    pub async fn new(client_id: &str) -> Self {
        let mut options = ConnectOptions::new(client_id)
            .with_keep_alive(Duration::from_secs(5))
            .with_clean_start(true)
            .with_session_expiry_interval(0)
            .with_automatic_reconnect(true);
        options.properties.maximum_packet_size = Some(1024 * 1024);
        let client = MqttClient::with_options(options);
        client.set_queue_on_disconnect(true).await;
        Self { client }
    }

    pub async fn connect(&self, host: &str, port: u16) -> anyhow::Result<()> {
        self.client.connect(&format!("mqtt://{host}:{port}")).await?;
        Ok(())
    }

    pub async fn subscribe(&self, base_topic: &str, relative_pattern: &str) -> anyhow::Result<MqttSubscription> {
        self.subscribe_all(base_topic, &[relative_pattern]).await
    }

    pub async fn subscribe_all(
        &self,
        base_topic: &str,
        relative_patterns: &[&str],
    ) -> anyhow::Result<MqttSubscription> {
        let (tx, rx) = mpsc::channel(128);
        for pattern in relative_patterns {
            let filter = topic::join_topic(base_topic, pattern);
            let id = subscription_id(&filter);
            let base = base_topic.to_owned();
            let tx = tx.clone();
            let options = SubscribeOptions {
                qos: QoS::AtLeastOnce,
                subscription_identifier: Some(id),
                ..Default::default()
            };
            self.client
                .subscribe_with_options(filter, options, move |message| {
                    // mqtt5 matches by topic, even when the broker sent separate copies for overlapping filters.
                    if !message.properties.subscription_identifiers.contains(&id) {
                        return;
                    }
                    let Some(topic) = topic::strip_topic(&base, &message.topic) else {
                        return;
                    };
                    let Ok(payload) = String::from_utf8(message.payload) else {
                        tracing::error!("Invalid UTF-8 on {}", message.topic);
                        return;
                    };
                    if let Err(error) = tx.try_send(MqttInMessage {
                        topic: topic.to_owned(),
                        payload,
                    }) {
                        tracing::error!("Cannot forward MQTT message on {}: {error}", message.topic);
                    }
                })
                .await?;
        }
        Ok(MqttSubscription::new(rx))
    }

    pub fn sender(&self, base_topic: impl Into<String>) -> MqttSender {
        MqttSender::new(self.client.clone(), base_topic)
    }
}
