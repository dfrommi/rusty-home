use super::metrics::{CommandMetric, CommandTargetSystem};
use infrastructure::MqttSender;
use serde_json::json;

pub struct Z2mCommandExecutor {
    sender: MqttSender,
}

impl Z2mCommandExecutor {
    pub fn new(mqtt_sender: MqttSender) -> Self {
        Self { sender: mqtt_sender }
    }

    fn record_executed(&self, device_id: &str) {
        CommandMetric::Executed {
            device_id: device_id.to_string(),
            system: CommandTargetSystem::Z2M,
        }
        .record();
    }

    pub async fn set_power(&self, device_id: &str, power_on: bool) -> anyhow::Result<()> {
        let set_topic = format!("{}/set", device_id);
        let power_state = if power_on { "ON" } else { "OFF" };

        self.sender
            .send_transient(
                set_topic,
                json!({
                     "state": power_state,
                })
                .to_string(),
            )
            .await?;

        self.record_executed(device_id);
        Ok(())
    }
}
