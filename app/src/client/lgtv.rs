use anyhow::{Context, bail};
use infrastructure::{Mqtt, MqttInMessage, MqttSender, MqttSubscription};

const ENERGY_SAVING: &str = "state/picture/energySaving";
const SYSTEM_ON: &str = "state/power/systemOn";
const PICCAP_POWER: &str = "state/piccap/power";

#[derive(Clone)]
pub struct LgTvClient {
    mqtt: Mqtt,
    base_topic: String,
    sender: MqttSender,
}

impl LgTvClient {
    pub fn new(mqtt: &Mqtt, base_topic: &str) -> Self {
        Self {
            mqtt: mqtt.clone(),
            base_topic: base_topic.to_owned(),
            sender: mqtt.sender(base_topic),
        }
    }

    pub fn device_id(&self) -> &str {
        self.base_topic.trim_matches('/')
    }

    pub async fn subscribe_state(&self) -> anyhow::Result<StateSubscription> {
        let receiver = self
            .mqtt
            .subscribe_all(&self.base_topic, &[ENERGY_SAVING, SYSTEM_ON, PICCAP_POWER])
            .await
            .context("Error subscribing to LG TV MQTT topics")?;
        Ok(StateSubscription(receiver))
    }

    pub async fn set_energy_saving(&self, on: bool) -> anyhow::Result<()> {
        let (topic, payload) = energy_saving_command(on);
        self.sender.send_transient(topic, payload).await
    }

    pub async fn set_piccap_power(&self, on: bool) -> anyhow::Result<()> {
        let (topic, payload) = piccap_power_command(on);
        self.sender.send_transient(topic, payload).await
    }
}

pub struct StateSubscription(MqttSubscription);

impl StateSubscription {
    pub async fn recv(&mut self) -> Option<State> {
        loop {
            let message = self.0.recv().await?;
            match parse(&message) {
                Ok(state) => return Some(state),
                Err(error) => tracing::error!("Error parsing LG TV MQTT message {:?}: {:?}", message, error),
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum State {
    EnergySaving(bool),
    SystemOn(bool),
    PiccapPower(bool),
}

fn parse(message: &MqttInMessage) -> anyhow::Result<State> {
    let payload = message.payload.as_str();
    Ok(match message.topic.as_str() {
        ENERGY_SAVING => State::EnergySaving(payload != "off"),
        SYSTEM_ON => State::SystemOn(match payload {
            "true" => true,
            "false" => false,
            _ => bail!("Unexpected systemOn payload: {payload}"),
        }),
        PICCAP_POWER => State::PiccapPower(match payload {
            "ON" => true,
            "OFF" => false,
            _ => bail!("Unexpected PicCap power payload: {payload}"),
        }),
        topic => bail!("Unexpected LG TV topic: {topic}"),
    })
}

fn energy_saving_command(on: bool) -> (&'static str, &'static str) {
    ("command/energySaving", if on { "auto" } else { "off" })
}

fn piccap_power_command(on: bool) -> (&'static str, &'static str) {
    ("command/piccap/power", if on { "ON" } else { "OFF" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_energy_saving_state_to_lg_tv_command_payload() {
        assert_eq!(energy_saving_command(true), ("command/energySaving", "auto"));
        assert_eq!(energy_saving_command(false), ("command/energySaving", "off"));
    }

    #[test]
    fn maps_ambilight_power_to_piccap_payload() {
        assert_eq!(piccap_power_command(true), ("command/piccap/power", "ON"));
        assert_eq!(piccap_power_command(false), ("command/piccap/power", "OFF"));
    }

    fn message(topic: &str, payload: &str) -> MqttInMessage {
        MqttInMessage {
            topic: topic.to_string(),
            payload: payload.to_string(),
        }
    }

    #[test]
    fn parses_tv_states() {
        for (topic, payload, state) in [
            ("state/picture/energySaving", "off", State::EnergySaving(false)),
            ("state/picture/energySaving", "high", State::EnergySaving(true)),
            ("state/picture/energySaving", "auto", State::EnergySaving(true)),
            ("state/power/systemOn", "true", State::SystemOn(true)),
            ("state/power/systemOn", "false", State::SystemOn(false)),
            ("state/piccap/power", "ON", State::PiccapPower(true)),
            ("state/piccap/power", "OFF", State::PiccapPower(false)),
        ] {
            assert_eq!(parse(&message(topic, payload)).unwrap(), state);
        }
    }

    #[test]
    fn rejects_invalid_piccap_power_values() {
        assert!(parse(&message("state/piccap/power", "on")).is_err());
    }

    #[test]
    fn rejects_invalid_system_power_values() {
        assert!(parse(&message("state/power/systemOn", "on")).is_err());
    }
}
