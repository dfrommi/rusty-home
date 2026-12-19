use anyhow::{Context, bail};
use infrastructure::{Mqtt, MqttSender, MqttSubscription};

#[derive(Clone)]
pub struct TasmotaClient {
    mqtt: Mqtt,
    base_topic: String,
    sender: MqttSender,
}

impl TasmotaClient {
    pub fn new(mqtt: &Mqtt, base_topic: &str) -> Self {
        Self {
            mqtt: mqtt.clone(),
            base_topic: base_topic.to_owned(),
            sender: mqtt.sender(base_topic),
        }
    }

    pub async fn subscribe_telemetry(&self) -> anyhow::Result<TelemetrySubscription> {
        let receiver = self
            .mqtt
            .subscribe_all(&self.base_topic, &["tele/+/SENSOR", "stat/+/POWER"])
            .await
            .context("Error subscribing to Tasmota MQTT topics")?;
        Ok(TelemetrySubscription(receiver))
    }

    pub async fn set_power(&self, device_id: &str, on: bool) -> anyhow::Result<()> {
        let (topic, payload) = power_command(device_id, on);
        self.sender.send_transient(topic, payload).await
    }
}

pub struct TelemetrySubscription(MqttSubscription);

impl TelemetrySubscription {
    pub async fn recv(&mut self) -> Option<Telemetry> {
        loop {
            let msg = self.0.recv().await?;
            match parse_telemetry(&msg.topic, &msg.payload) {
                Ok(Some(event)) => return Some(event),
                Ok(None) => continue,
                Err(error) => tracing::error!("Error parsing Tasmota message {:?}: {:?}", msg, error),
            }
        }
    }
}

#[derive(Debug)]
pub struct Telemetry {
    pub device_id: String,
    pub value: TelemetryValue,
}

#[derive(Debug)]
pub enum TelemetryValue {
    Energy(EnergyReport),
    Power(bool),
}

fn parse_telemetry(topic: &str, payload: &str) -> anyhow::Result<Option<Telemetry>> {
    let Some(topic) = parse_tasmota_topic(topic) else {
        return Ok(None);
    };
    let device_id = topic.device_id().to_owned();
    let value = match topic {
        TasmotaTopic::Sensor { .. } => {
            let Some(report) = serde_json::from_str::<TeleMessage>(payload)?.energy_report else {
                return Ok(None);
            };
            TelemetryValue::Energy(report)
        }
        TasmotaTopic::Power { .. } => TelemetryValue::Power(parse_power(&device_id, payload)?),
    };
    Ok(Some(Telemetry { device_id, value }))
}

fn power_command(device_id: &str, on: bool) -> (String, &'static str) {
    (format!("cmnd/{device_id}/Power1"), if on { "ON" } else { "OFF" })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TasmotaTopic<'a> {
    Sensor { device_id: &'a str },
    Power { device_id: &'a str },
}

impl TasmotaTopic<'_> {
    fn device_id(&self) -> &str {
        match self {
            Self::Sensor { device_id } | Self::Power { device_id } => device_id,
        }
    }
}

fn parse_tasmota_topic(topic: &str) -> Option<TasmotaTopic<'_>> {
    if let Some(rest) = topic.strip_prefix("tele/") {
        rest.strip_suffix("/SENSOR")
            .map(|device_id| TasmotaTopic::Sensor { device_id })
    } else if let Some(rest) = topic.strip_prefix("stat/") {
        rest.strip_suffix("/POWER")
            .map(|device_id| TasmotaTopic::Power { device_id })
    } else {
        None
    }
}

fn parse_power(device_id: &str, payload: &str) -> anyhow::Result<bool> {
    let state = match payload {
        "ON" => true,
        "OFF" => false,
        _ => bail!("Unexpected payload for PowerToggle {}: {}", device_id, payload),
    };

    Ok(state)
}

#[derive(Debug, Clone, serde::Deserialize)]
struct TeleMessage {
    #[serde(rename = "ENERGY")]
    energy_report: Option<EnergyReport>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct EnergyReport {
    pub power: f64,
    pub total: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_use_power_one() {
        assert_eq!(power_command("plug", true), ("cmnd/plug/Power1".to_owned(), "ON"));
        assert_eq!(power_command("plug", false), ("cmnd/plug/Power1".to_owned(), "OFF"));
    }

    #[test]
    fn supported_tasmota_topics_are_explicit() {
        assert_eq!(
            parse_tasmota_topic("tele/apple-tv/SENSOR"),
            Some(TasmotaTopic::Sensor { device_id: "apple-tv" })
        );
        assert_eq!(
            parse_tasmota_topic("stat/irheater/POWER"),
            Some(TasmotaTopic::Power { device_id: "irheater" })
        );
        assert_eq!(parse_tasmota_topic("tele/apple-tv/POWER"), None);
    }

    #[test]
    fn unknown_power_payload_is_parse_error() {
        assert!(parse_power("irheater", "UNKNOWN").is_err());
    }

    #[test]
    fn non_energy_telemetry_is_noop() {
        assert!(
            parse_telemetry("tele/plug/SENSOR", r#"{"StatusSNS":{}}"#)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn test_deserialize_energy_report() {
        let json = r#"{
            "Time":"2025-01-11T23:10:38",
            "ENERGY":{
                "TotalStartTime":"2022-11-28T13:42:21",
                "Total":6.096,
                "Yesterday":0.040,
                "Today":0.030,
                "Period":0,
                "Power":1,
                "ApparentPower":4,
                "ReactivePower":4,
                "Factor":0.25,
                "Voltage":230,
                "Current":0.019
            }
        }"#;

        let event = parse_telemetry("tele/plug/SENSOR", json).unwrap().unwrap();
        assert_eq!(event.device_id, "plug");
        let TelemetryValue::Energy(energy_report) = event.value else {
            panic!("expected energy report")
        };

        assert_eq!(energy_report.power, 1.0);
        assert_eq!(energy_report.total, 6.096);
    }
}
