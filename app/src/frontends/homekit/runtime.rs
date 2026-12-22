use std::collections::HashMap;

use infrastructure::{EventListener, MqttInMessage, MqttSender, MqttSubscription};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use super::{
    HomekitEvent, HomekitService, HomekitTarget, HomekitTargetConfig,
    accessory::{HomekitCommand, HomekitCommandPolicy, HomekitRegistry},
    hap::HomekitCharacteristic,
};
use crate::{
    home_state::{HomeStateClient, HomeStateValue},
    trigger::{TriggerClient, UserTrigger, UserTriggerTarget},
};

const SYNC_ID: &str = "rusty-home-sync";

#[derive(Deserialize)]
struct BridgeAccessory {
    services: HashMap<String, String>,
}

type Inventory = HashMap<String, BridgeAccessory>;

pub struct HomekitRunner {
    registry: HomekitRegistry,
    state_change_rx: EventListener<HomeStateValue>,
    home_state: HomeStateClient,
    mqtt_sender: MqttSender,
    mqtt_receiver: MqttSubscription,
    trigger_client: TriggerClient,
    trigger_debounce: HashMap<UserTriggerTarget, JoinHandle<()>>,
}

impl HomekitRunner {
    pub fn new(
        registry: HomekitRegistry,
        state_change_rx: EventListener<HomeStateValue>,
        home_state: HomeStateClient,
        mqtt_sender: MqttSender,
        mqtt_receiver: MqttSubscription,
        trigger_client: TriggerClient,
    ) -> Self {
        Self {
            registry,
            state_change_rx,
            home_state,
            mqtt_sender,
            mqtt_receiver,
            trigger_client,
            trigger_debounce: HashMap::new(),
        }
    }

    pub async fn run(mut self) {
        let mut refresh = tokio::time::interval(std::time::Duration::from_secs(15 * 60));
        refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                event = self.mqtt_receiver.recv() => match event {
                    Some(mqtt_msg) => {
                        self.handle_mqtt_message(mqtt_msg).await;
                    },
                    None => {
                        tracing::error!("Homekit MQTT receiver channel closed");
                        return;
                    }
                },

                state_change = self.state_change_rx.recv() => {
                    let Some(state) = state_change else { return };
                    self.handle_state_change(state).await;
                }
                _ = refresh.tick() => {
                    let request = json!({"name": "*", "request_id": SYNC_ID});
                    if let Err(error) = self.mqtt_sender.send_transient("to/get", request.to_string()).await {
                        tracing::warn!(?error, "Cannot request Homebridge inventory");
                    }
                    if let Some(snapshot) = self.home_state.snapshot() {
                        let exports = self.registry.export_snapshot(&snapshot);
                        self.publish_events(exports).await;
                    }
                }
            }
        }
    }

    async fn handle_state_change(&mut self, state: HomeStateValue) {
        let exports = self.registry.export_state(&state);
        self.publish_events(exports).await;
    }

    async fn publish_events(&mut self, events: Vec<HomekitEvent>) {
        //example
        // {"name": "flex_lamp", "service_name": "light", "characteristic": "On", "value": true}
        #[derive(Debug, Serialize)]
        struct OutgoingMessage {
            name: String,
            #[serde(rename = "service_name")]
            service: HomekitService,
            characteristic: HomekitCharacteristic,
            value: serde_json::Value,
        }

        for event in events {
            let export = OutgoingMessage {
                name: event.target.name,
                service: event.target.service,
                characteristic: event.target.characteristic,
                value: event.value,
            };
            let topic = "to/set";
            let payload = match serde_json::to_string(&export) {
                Ok(payload) => payload,
                Err(error) => {
                    tracing::error!("Error serializing Homekit outgoing message: {:?} -- {:?}", export, error);
                    continue;
                }
            };

            if let Err(error) = self.mqtt_sender.send_transient(topic, payload).await {
                tracing::error!("Error sending MQTT message to Homekit: {} -- {:?}", topic, error);
            }
        }
    }

    async fn handle_mqtt_message(&mut self, msg: MqttInMessage) {
        if msg.topic == "from/response" {
            match inventory_response(&msg.payload) {
                Ok(Some(inventory)) => self.sync_accessories(inventory).await,
                Ok(None) => (),
                Err(error) => tracing::warn!(?error, "Invalid Homebridge response"),
            }
            return;
        }

        //example
        // {"name": "flex_lamp", "service_name": "light", "characteristic": "On", "value": true}
        #[derive(Deserialize, Debug)]
        struct IncomingMessage {
            name: String,
            #[serde(rename = "service_name")]
            service: HomekitService,
            characteristic: HomekitCharacteristic,
            value: serde_json::Value,
        }

        let incoming: IncomingMessage = match serde_json::from_str(&msg.payload) {
            Ok(msg) => msg,
            Err(e) => {
                tracing::error!("Error parsing incoming Homekit message: {:?} -- {:?}", msg.payload, e);
                return;
            }
        };

        let state = HomekitEvent {
            target: HomekitTarget::new(incoming.name, incoming.service, incoming.characteristic),
            value: incoming.value,
        };

        tracing::debug!("Processing Homekit MQTT event: {:?}", state);

        for command in self.registry.process_triggers(&state) {
            self.handle_command(command);
        }

        let pending_events = self.registry.export_pending_events();
        self.publish_events(pending_events).await;
    }

    fn handle_command(&mut self, command: HomekitCommand) {
        match command.policy {
            HomekitCommandPolicy::Debounced { target } => {
                self.cancel_debounced(&target);
                self.schedule_debounced(target, command.trigger);
            }
            HomekitCommandPolicy::Immediate { cancel_pending } => {
                if let Some(target) = cancel_pending {
                    self.cancel_debounced(&target);
                }

                Self::execute_trigger(self.trigger_client.clone(), command.trigger);
            }
        }
    }

    fn cancel_debounced(&mut self, target: &UserTriggerTarget) {
        if let Some(handle) = self.trigger_debounce.remove(target) {
            handle.abort();
        }
    }

    fn schedule_debounced(&mut self, target: UserTriggerTarget, trigger: UserTrigger) {
        tracing::info!("Debouncing Homekit command for target: {:?}", target);

        let trigger_client = self.trigger_client.clone();
        let handle = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(2000)).await;

            Self::execute_trigger(trigger_client, trigger);
        });

        self.trigger_debounce.insert(target, handle);
    }

    fn execute_trigger(trigger_client: TriggerClient, trigger: UserTrigger) {
        tracing::info!("Received Homekit trigger: {:?}", trigger);
        if let Err(e) = trigger_client.add_trigger(trigger.clone()) {
            tracing::error!("Error processing Homekit trigger {:?}: {:?}", trigger, e);
        }
    }

    async fn sync_accessories(&mut self, inventory: Inventory) {
        for (topic, payload) in sync_messages(self.registry.get_device_config(), inventory) {
            // Give Homebridge time to create an accessory before adding its other services.
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            tracing::debug!(topic, %payload, "Updating Homebridge");
            if let Err(error) = self.mqtt_sender.send_transient(topic, payload.to_string()).await {
                tracing::warn!(topic, %payload, ?error, "Cannot update Homebridge");
            }
        }
    }
}

fn inventory_response(payload: &str) -> serde_json::Result<Option<Inventory>> {
    let mut response: serde_json::Map<String, Value> = serde_json::from_str(payload)?;
    if response.get("ack") == Some(&Value::Bool(false)) {
        tracing::debug!(payload, "Homebridge rejected request");
    }
    if response.remove("request_id") != Some(json!(SYNC_ID)) {
        return Ok(None);
    }
    serde_json::from_value(Value::Object(response)).map(Some)
}

fn sync_messages(config: Vec<HomekitTargetConfig>, mut inventory: Inventory) -> Vec<(&'static str, Value)> {
    let mut desired = HashMap::<String, HashMap<String, Value>>::new();
    for entry in config {
        let HomekitTarget {
            name,
            service,
            characteristic,
        } = entry.target;
        let services = desired.entry(name.clone()).or_default();
        let payload = services
            .entry(service.to_string())
            .or_insert_with(|| json!({"name": name, "service_name": service, "service": service}));
        payload[characteristic.to_string()] = entry.config.unwrap_or_else(|| json!("default"));
    }

    let mut messages = Vec::new();
    for (name, services) in desired {
        let existing = inventory.remove(&name);
        let mut topic = if existing.is_some() { "to/add/service" } else { "to/add" };
        let mut stale = existing.map(|a| a.services).unwrap_or_default();
        let mut has_matching_service = false;
        for (service, payload) in services {
            if stale.remove(&service).is_some() {
                has_matching_service = true;
            } else {
                messages.push((topic, payload));
                topic = "to/add/service";
            }
        }
        // Wait for a later inventory to confirm a replacement before removing the last service.
        if has_matching_service {
            for service in stale.keys() {
                messages.push(("to/remove/service", json!({"name": name, "service_name": service})));
            }
        }
    }
    // This Homebridge instance belongs exclusively to Rusty Home.
    for name in inventory.keys() {
        messages.push(("to/remove", json!({"name": name})));
    }
    messages
}

#[cfg(test)]
mod tests {
    use assert_json_diff::assert_json_eq;

    use super::*;

    #[test]
    fn test_service_registration_payload() {
        let name = "Test Sensor".to_string();
        let service = HomekitService::TemperatureSensor;
        let characteristics = vec![
            HomekitTarget::new(name.clone(), service.clone(), HomekitCharacteristic::CurrentTemperature).into_config(),
        ];

        let messages = sync_messages(characteristics, Inventory::new());
        assert_eq!(messages[0].0, "to/add");
        let payload = &messages[0].1;

        assert_json_eq!(
            payload,
            serde_json::json!({
                "name": name,
                "service_name": "TemperatureSensor",
                "service": "TemperatureSensor",
                "CurrentTemperature": "default"
            })
        );
    }

    #[test]
    fn removes_only_stale_services_and_accessories() -> anyhow::Result<()> {
        let inventory = inventory_response(
            r#"{
            "request_id": "rusty-home-sync",
            "Sensor": {"services": {"TemperatureSensor": "TemperatureSensor", "old": "Switch"}},
            "Gone": {"services": {"Switch": "Switch"}}
        }"#,
        )?
        .unwrap_or_default();
        let config = vec![
            HomekitTarget::new(
                "Sensor".into(),
                HomekitService::TemperatureSensor,
                HomekitCharacteristic::CurrentTemperature,
            )
            .into_config(),
        ];
        assert_eq!(
            sync_messages(config, inventory),
            vec![
                ("to/remove/service", json!({"name": "Sensor", "service_name": "old"})),
                ("to/remove", json!({"name": "Gone"})),
            ]
        );
        Ok(())
    }

    #[test]
    fn waits_for_replacement_before_removing_last_service() -> anyhow::Result<()> {
        let inventory = serde_json::from_value(json!({"Lamp": {"services": {"Switch": "Switch"}}}))?;
        let config =
            vec![HomekitTarget::new("Lamp".into(), HomekitService::Lightbulb, HomekitCharacteristic::On).into_config()];
        let messages = sync_messages(config, inventory);
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].0, "to/add/service");
        Ok(())
    }

    #[test]
    fn ignores_unrelated_responses_and_rejects_malformed_inventory() -> anyhow::Result<()> {
        assert!(inventory_response(r#"{"ack": true, "request_id": 0}"#)?.is_none());
        assert!(inventory_response(r#"{"request_id":"rusty-home-sync", "Lamp": {}}"#).is_err());
        Ok(())
    }
}
