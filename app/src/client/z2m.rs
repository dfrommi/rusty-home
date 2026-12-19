use crate::core::time::DateTime;
use anyhow::Context;
use infrastructure::{Mqtt, MqttInMessage, MqttSender, MqttSubscription};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Clone)]
pub struct Z2mClient {
    mqtt: Mqtt,
    base_topic: String,
    sender: MqttSender,
}

impl Z2mClient {
    pub fn new(mqtt: &Mqtt, base_topic: &str) -> Self {
        Self {
            mqtt: mqtt.clone(),
            base_topic: base_topic.to_owned(),
            sender: mqtt.sender(base_topic),
        }
    }

    pub async fn subscribe_reports(&self) -> anyhow::Result<Reports> {
        self.subscribe_device_reports(&["#"]).await
    }

    pub async fn subscribe_device_reports(&self, devices: &[&str]) -> anyhow::Result<Reports> {
        let receiver = self
            .mqtt
            .subscribe_all(&self.base_topic, devices)
            .await
            .context("Error subscribing to Z2M MQTT topics")?;
        Ok(Reports(receiver))
    }

    pub async fn subscribe_actions(&self) -> anyhow::Result<Actions> {
        Ok(Actions {
            reports: self.subscribe_reports().await?,
            devices: None,
        })
    }

    pub async fn set_power(&self, device_id: &str, on: bool) -> anyhow::Result<()> {
        self.set(device_id, power_payload(on)).await
    }

    pub async fn set(&self, device_id: &str, payload: Value) -> anyhow::Result<()> {
        self.sender
            .send_transient(set_topic(device_id), payload.to_string())
            .await
    }
}

pub struct Reports(MqttSubscription);

impl Reports {
    pub async fn recv(&mut self) -> Option<Report> {
        loop {
            if let Some(report) = Report::from_message(self.0.recv().await?) {
                return Some(report);
            }
        }
    }
}

#[derive(Debug)]
pub struct Report {
    pub device_id: String,
    pub payload: String,
}

impl Report {
    fn from_message(msg: MqttInMessage) -> Option<Self> {
        if msg.topic.ends_with("/set") {
            return None;
        }
        Some(Self {
            device_id: msg.topic,
            payload: msg.payload,
        })
    }

    // One device can have multiple configured channels. Decode each independently.
    pub fn climate(&self) -> serde_json::Result<ClimateSensor> {
        serde_json::from_str(&self.payload)
    }

    pub fn contact(&self) -> serde_json::Result<ContactSensor> {
        serde_json::from_str(&self.payload)
    }

    pub fn power_plug(&self) -> serde_json::Result<PowerPlug> {
        serde_json::from_str(&self.payload)
    }
}

pub struct Actions {
    reports: Reports,
    devices: Option<HashSet<String>>,
}

pub struct Action {
    pub device_id: String,
    pub action: String,
}

impl Actions {
    pub fn for_devices<'a>(mut self, devices: impl Iterator<Item = &'a str>) -> Self {
        self.devices = Some(devices.map(str::to_owned).collect());
        self
    }

    pub async fn recv(&mut self) -> Option<Action> {
        loop {
            let report = self.reports.recv().await?;
            if self
                .devices
                .as_ref()
                .is_some_and(|devices| !devices.contains(&report.device_id))
            {
                continue;
            }
            match action(&report.payload) {
                Ok(Some(action)) => {
                    return Some(Action {
                        device_id: report.device_id,
                        action,
                    });
                }
                Ok(None) => continue,
                Err(e) => tracing::error!("Error parsing Z2M remote payload for {}: {:?}", report.device_id, e),
            }
        }
    }
}

fn action(payload: &str) -> anyhow::Result<Option<String>> {
    #[derive(Deserialize)]
    struct Payload {
        action: Option<String>,
    }

    let payload: Payload = serde_json::from_str(payload)?;

    Ok(payload.action)
}

fn set_topic(device_id: &str) -> String {
    format!("{device_id}/set")
}

fn power_payload(on: bool) -> Value {
    json!({"state": if on { "ON" } else { "OFF" }})
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ClimateSensor {
    pub temperature: f64,
    pub humidity: f64,
    pub last_seen: DateTime,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ContactSensor {
    pub contact: bool,
    pub last_seen: DateTime,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct PowerPlug {
    #[serde(rename = "power")]
    pub current_power_w: f64,
    #[serde(rename = "energy")]
    pub total_energy_kwh: f64,
    state: String,
    pub last_seen: DateTime,
}

impl PowerPlug {
    pub fn powered(&self) -> bool {
        self.state == "ON"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_command_topics() {
        let msg = MqttInMessage {
            topic: "living_room/sensor/set".to_string(),
            payload: "{}".to_string(),
        };

        assert!(Report::from_message(msg).is_none());
    }

    #[test]
    fn power_commands_preserve_nested_names() {
        assert_eq!(set_topic("room/plug"), "room/plug/set");
        assert_eq!(power_payload(true), json!({"state":"ON"}));
        assert_eq!(power_payload(false), json!({"state":"OFF"}));
    }

    #[test]
    fn remote_actions_are_optional_but_must_be_strings() {
        assert_eq!(action(r#"{"action":"on"}"#).unwrap().as_deref(), Some("on"));
        assert!(action("{}").unwrap().is_none());
        assert!(action(r#"{"action":4}"#).is_err());
    }
}
