use crate::core::time::DateTime;
use anyhow::Context;
use infrastructure::{HttpClientConfig, Mqtt, MqttSubscription};
use reqwest_middleware::ClientWithMiddleware;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Deserialize, Debug)]
pub struct StateChangedEvent {
    pub entity_id: String,
    pub state: StateValue,
    pub last_changed: DateTime,
    pub last_updated: DateTime,
    pub attributes: HashMap<String, Value>,
}

#[derive(Debug)]
pub enum StateValue {
    Available(String),
    Unavailable,
}

impl<'de> Deserialize<'de> for StateValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        match value.as_str() {
            "unavailable" => Ok(StateValue::Unavailable),
            _ => Ok(StateValue::Available(value)),
        }
    }
}

#[derive(Clone)]
pub struct HomeAssistantClient {
    mqtt: Mqtt,
    event_topic: String,
    client: ClientWithMiddleware,
    base_url: String,
}

impl HomeAssistantClient {
    pub fn new(mqtt: &Mqtt, settings: &crate::settings::HomeAssistantSettings) -> anyhow::Result<Self> {
        let client = HttpClientConfig::new(Some(settings.token.clone())).new_tracing_client()?;

        Ok(Self {
            mqtt: mqtt.clone(),
            event_topic: settings.topic_event.clone(),
            client,
            base_url: settings.url.clone(),
        })
    }

    pub async fn get_current_state(&self) -> anyhow::Result<Vec<StateChangedEvent>> {
        let response = self.client.get(format!("{}/api/states", self.base_url)).send().await?;

        response
            .json::<Vec<StateChangedEvent>>()
            .await
            .context("Error getting all states")
    }

    pub async fn set_power(&self, domain: &str, id: &str, on: bool) -> anyhow::Result<()> {
        let service = if on { "turn_on" } else { "turn_off" };
        self.call_service(domain, service, json!({"entity_id": [id]})).await
    }

    pub async fn fan_preset(&self, service: &str, id: &str, preset: &str) -> anyhow::Result<()> {
        self.call_service("fan", service, json!({"entity_id": [id], "preset_mode": preset}))
            .await
    }

    pub async fn clear_notification(&self, service: &str, tag: &str) -> anyhow::Result<()> {
        self.notify(service, json!({"message": "clear_notification", "data": {"tag": tag}}))
            .await
    }

    pub async fn notify(&self, service: &str, payload: Value) -> anyhow::Result<()> {
        self.call_service("notify", service, payload).await
    }

    #[tracing::instrument(skip(self))]
    async fn call_service(&self, domain: &str, service: &str, service_data: serde_json::Value) -> anyhow::Result<()> {
        let url = format!("{}/api/services/{}/{}", self.base_url, domain, service);

        tracing::info!("Calling HA service {}: {:?}", url, serde_json::to_string(&service_data)?);

        let response = self.client.post(url).json(&service_data).send().await?;
        let status = response.status();
        let body = response.text().await?;
        tracing::info!("Response: {} - {}", status, body);

        if !status.is_success() {
            anyhow::bail!("Home Assistant service returned HTTP status {status}");
        }

        Ok(())
    }
}

pub fn notification(title: &str, message: &str, tag: &str) -> Value {
    json!({"title": title, "message": message, "data": {"tag": tag}})
}

pub fn progress_notification(mut notification: Value, icon: &str, progress: i64, max: i64, end: Option<i64>) -> Value {
    let data = &mut notification["data"];
    data["live_update"] = json!(true);
    data["progress"] = json!(progress);
    data["progress_max"] = json!(max);
    data["progress_bar_direction"] = json!("increasing");
    data["notification_icon"] = json!(icon);
    if let Some(end) = end {
        data["silent"] = json!(true);
        data["chronometer"] = json!(true);
        data["when_relative"] = json!(false);
        data["when"] = json!(end);
    }
    notification
}

impl HomeAssistantClient {
    async fn subscribe_events(&self) -> anyhow::Result<MqttSubscription> {
        self.mqtt
            .subscribe(&self.event_topic, "")
            .await
            .context("Error subscribing to Home Assistant MQTT topic")
    }

    pub async fn subscribe_hue_events(&self) -> anyhow::Result<HueEvents> {
        Ok(HueEvents(self.subscribe_events().await?))
    }

    pub async fn subscribe_state_changes(&self) -> anyhow::Result<StateChanges> {
        Ok(StateChanges(self.subscribe_events().await?))
    }
}

pub struct HueEvents(MqttSubscription);

impl HueEvents {
    pub async fn recv(&mut self) -> Option<HueEvent> {
        loop {
            let msg = self.0.recv().await?;
            match parse_hue_event(&msg.payload) {
                Ok(Some(event)) => return Some(event),
                Ok(None) => continue,
                Err(e) => tracing::error!("Error parsing Home Assistant remote payload: {:?}", e),
            }
        }
    }
}

pub struct StateChanges(MqttSubscription);

impl StateChanges {
    pub async fn recv(&mut self) -> Option<StateChangedEvent> {
        loop {
            let Some(msg) = self.0.recv().await else {
                tracing::error!("Error parsing MQTT message: channel closed");
                return None;
            };

            match parse_ha_event_payload(&msg.payload) {
                Ok(Some(event)) => return Some(event),
                Ok(None) => tracing::trace!("Received unsupported event: {:?}", msg.payload),
                Err(e) => tracing::error!("Error parsing MQTT message: {}", e),
            }
        }
    }
}

fn parse_ha_event_payload(payload: &str) -> anyhow::Result<Option<StateChangedEvent>> {
    match serde_json::from_str::<HaEvent>(payload)? {
        HaEvent::StateChanged { new_state: event, .. } => Ok(Some(event)),
        HaEvent::Unknown(_) => Ok(None),
    }
}

#[derive(Deserialize, Debug)]
#[serde(tag = "event_type", content = "event_data")]
enum HaEvent {
    #[serde(rename = "state_changed")]
    StateChanged {
        #[allow(dead_code)]
        entity_id: String,
        new_state: StateChangedEvent,
    },

    #[serde(untagged)]
    Unknown(#[allow(dead_code)] serde_json::Value),
}

#[derive(Debug, Deserialize)]
pub struct HueEvent {
    #[serde(rename = "id")]
    pub device_id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub subtype: u8,
}

fn parse_hue_event(payload: &str) -> anyhow::Result<Option<HueEvent>> {
    #[derive(Deserialize)]
    struct Payload {
        event_type: String,
        event_data: serde_json::Value,
    }

    let payload: Payload = serde_json::from_str(payload)?;

    if payload.event_type != "hue_event" {
        return Ok(None);
    }

    Ok(Some(serde_json::from_value(payload.event_data)?))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    async fn test_client(url: String) -> HomeAssistantClient {
        HomeAssistantClient::new(
            &Mqtt::new("ha-test").await,
            &crate::settings::HomeAssistantSettings {
                topic_event: "events".into(),
                url,
                token: "token".into(),
            },
        )
        .unwrap()
    }

    #[test]
    fn unsupported_ha_event_payload_is_ignored() {
        let event = parse_ha_event_payload(r#"{"event_type":"call_service","event_data":{"domain":"light"}}"#).unwrap();

        assert!(event.is_none());
    }

    #[test]
    fn malformed_ha_event_payload_is_an_error() {
        assert!(parse_ha_event_payload("not json").is_err());
    }

    #[test]
    fn parses_hue_event() {
        let event = parse_hue_event(
            r#"{"event_type":"hue_event","event_data":{"id":"dimmer_bett_button","type":"initial_press","subtype":4}}"#,
        )
        .unwrap();

        let event = event.unwrap();
        assert_eq!(event.device_id, "dimmer_bett_button");
        assert_eq!(event.event_type, "initial_press");
        assert_eq!(event.subtype, 4);
    }

    #[test]
    fn ignores_non_hue_events() {
        assert!(
            parse_hue_event(r#"{"event_type":"state_changed","event_data":{}}"#)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn malformed_hue_data_is_only_an_error_for_hue_consumers() {
        let payload = r#"{"event_type":"hue_event","event_data":{}}"#;
        assert!(parse_hue_event(payload).is_err());
        assert!(parse_ha_event_payload(payload).unwrap().is_none());
    }

    #[tokio::test]
    async fn loads_initial_states_with_bearer_token() {
        let mut server = mockito::Server::new_async().await;
        let state = json!({
            "entity_id": "sensor.test", "state": "unavailable", "attributes": {},
            "last_changed": "2025-01-01T00:00:00Z", "last_updated": "2025-01-01T00:00:00Z"
        });
        let event = json!({"event_type":"state_changed","event_data":{"entity_id":"sensor.test","new_state":state}});
        let change = parse_ha_event_payload(&event.to_string()).unwrap().unwrap();
        assert_eq!(change.entity_id, "sensor.test");
        let states = server
            .mock("GET", "/api/states")
            .match_header("authorization", "Bearer token")
            .with_body(json!([state]).to_string())
            .create_async()
            .await;
        let client = test_client(server.url()).await;
        let result = client.get_current_state().await.unwrap();
        assert!(matches!(result[0].state, StateValue::Unavailable));
        states.assert_async().await;
    }

    #[test]
    fn completed_notifications_have_no_countdown() {
        let payload = progress_notification(notification("title", "message", "tag"), "icon", 100, 100, None);
        assert_eq!(
            payload,
            json!({
                "title": "title", "message": "message",
                "data": {
                    "tag": "tag", "live_update": true, "progress": 100, "progress_max": 100,
                    "progress_bar_direction": "increasing", "notification_icon": "icon"
                }
            })
        );
    }

    #[tokio::test]
    async fn home_assistant_service_error_is_returned() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock("POST", "/api/services/light/turn_on")
            .with_status(500)
            .expect(1)
            .create_async()
            .await;
        let client = test_client(server.url()).await;
        assert!(client.set_power("light", "light.hue_go", true).await.is_err());
        mock.assert_async().await;
    }
}
