use mqtt5::{MqttClient, PublishOptions, QoS};

#[derive(Clone)]
pub struct MqttSender {
    client: MqttClient,
    base_topic: String,
}

impl MqttSender {
    pub(super) fn new(client: MqttClient, base_topic: impl Into<String>) -> Self {
        Self {
            client,
            base_topic: base_topic.into(),
        }
    }

    pub async fn send_retained(&self, topic: impl Into<String>, payload: impl Into<String>) -> anyhow::Result<()> {
        self.send(topic.into(), payload.into(), true).await
    }

    pub async fn send_transient(&self, topic: impl Into<String>, payload: impl Into<String>) -> anyhow::Result<()> {
        self.send(topic.into(), payload.into(), false).await
    }

    #[tracing::instrument(skip_all, fields(topic = %topic, otel.name = format!("MQTT publish {}", topic)))]
    async fn send(&self, topic: String, payload: String, retain: bool) -> anyhow::Result<()> {
        let topic = super::topic::join_topic(&self.base_topic, &topic);
        tracing::debug!("Publishing MQTT message to {topic} (retain={retain}): {:?}", payload);

        let options = PublishOptions {
            qos: QoS::ExactlyOnce,
            retain,
            ..Default::default()
        };
        self.client.publish_with_options(topic, payload, options).await?;
        Ok(())
    }
}
