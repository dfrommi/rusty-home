use std::collections::HashMap;

use infrastructure::{EventListener, MqttInMessage, MqttSender, MqttSubscription};
use serde::{Deserialize, Serialize};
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
        self.register_accessory().await;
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

    async fn register_accessory(&mut self) {
        let bootstrap_data = self.get_bootstrap_data();

        let mut already_registered: Vec<String> = vec![];

        for ((name, service), characteristics) in bootstrap_data {
            //make sure accessory is created before service is added
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;

            let topic = if already_registered.contains(&name) {
                "to/add/service"
            } else {
                already_registered.push(name.clone());
                "to/add"
            };

            let payload = Self::service_registration_payload(name.clone(), service.clone(), &characteristics);

            if let Err(e) = self.mqtt_sender.send_transient(topic, payload.to_string()).await {
                tracing::error!("Error sending MQTT message to Homekit: {} -- {:?}", topic, e);
            }
        }
    }

    fn get_bootstrap_data(&mut self) -> HashMap<(String, HomekitService), Vec<HomekitTargetConfig>> {
        self.registry
            .get_device_config()
            .into_iter()
            .map(|entry| {
                let key = (entry.target.name.clone(), entry.target.service.clone());
                (key, entry)
            })
            .fold(HashMap::new(), |mut acc, (key, entry)| {
                acc.entry(key).or_default().push(entry);
                acc
            })
    }

    #[allow(clippy::expect_used)]
    fn service_registration_payload(
        name: String,
        service: HomekitService,
        characteristics: &[HomekitTargetConfig],
    ) -> serde_json::Value {
        #[derive(Serialize)]
        struct Payload {
            name: String,
            service_name: HomekitService,
            service: HomekitService,
            #[serde(flatten)]
            config: HashMap<HomekitCharacteristic, serde_json::Value>,
        }

        let mut config = HashMap::<HomekitCharacteristic, serde_json::Value>::new();
        for characteristic in characteristics.iter() {
            let value = characteristic
                .config
                .clone()
                .unwrap_or_else(|| serde_json::Value::String("default".to_string()));
            config.insert(characteristic.target.characteristic.clone(), value);
        }

        let payload = Payload {
            name,
            service_name: service.clone(),
            service,
            config,
        };

        serde_json::to_value(payload).expect("Error serializing Homekit service registration payload")
    }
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

        let payload = HomekitRunner::service_registration_payload(name.clone(), service.clone(), &characteristics);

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
}
