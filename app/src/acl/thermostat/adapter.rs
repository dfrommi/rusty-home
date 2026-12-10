use std::collections::HashMap;

use anyhow::Context;
use infrastructure::{Mqtt, MqttSender, MqttSubscription};
use serde_json::json;

use crate::{
    acl::thermostat::{ThermostatReport, ThermostatTarget},
    core::{domain::Radiator, id::ExternalId, math::round_to_one_decimal, time::DateTime, unit::DegreeCelsius},
};

pub struct Z2mThermostatAdapter {
    receiver: MqttSubscription,
    pub sender: MqttSender,
}

impl Z2mThermostatAdapter {
    pub async fn new(mqtt: &mut Mqtt, event_topic: &str) -> anyhow::Result<Self> {
        let topics = Radiator::variants()
            .iter()
            .map(|radiator| device_id(*radiator))
            .collect::<Vec<_>>();
        let receiver = mqtt
            .subscribe_all(event_topic, &topics)
            .await
            .context("Error subscribing to thermostat Z2M topics")?;

        Ok(Self {
            receiver,
            sender: mqtt.sender(event_topic),
        })
    }

    pub fn device_ids() -> Vec<String> {
        Radiator::variants()
            .iter()
            .map(|radiator| device_id(*radiator).to_owned())
            .collect()
    }

    pub async fn recv(&mut self) -> Option<anyhow::Result<ThermostatReport>> {
        loop {
            let message = self.receiver.recv().await?;
            let Some(radiator) = Radiator::variants()
                .iter()
                .find(|radiator| message.topic == device_id(**radiator))
                .copied()
            else {
                continue;
            };

            emit_debug_metrics(&message.topic, &message.payload, radiator.ext_id());
            return Some(parse_report(&message.topic, radiator, &message.payload));
        }
    }
}

pub async fn send_target(sender: &MqttSender, radiator: Radiator, target: &ThermostatTarget) -> anyhow::Result<()> {
    let device_id = device_id(radiator);
    sender
        .send_transient(format!("{device_id}/set"), heating_payload(device_id, target).to_string())
        .await?;
    record_executed(device_id);
    Ok(())
}

pub async fn send_external_temperature(
    sender: &MqttSender,
    radiator: Radiator,
    temperature: DegreeCelsius,
) -> anyhow::Result<()> {
    let device_id = device_id(radiator);
    let temperature = round_to_one_decimal(temperature.0);
    sender
        .send_transient(
            format!("{device_id}/set"),
            json!({
                "external_temperature_input": temperature,
                "temperature_sensor_select": "remote_temperature"
            })
            .to_string(),
        )
        .await
}

fn device_id(radiator: Radiator) -> &'static str {
    match radiator {
        Radiator::LivingRoomBig => "living_room/radiator_thermostat_big_sonoff_v2",
        Radiator::LivingRoomSmall => "living_room/radiator_thermostat_small_sonoff_v2",
        Radiator::Bedroom => "bedroom/radiator_thermostat_sonoff_v2",
        Radiator::Kitchen => "kitchen/radiator_thermostat_sonoff_v2",
        Radiator::RoomOfRequirements => "room_of_requirements/radiator_thermostat_sonoff_v2",
        Radiator::Bathroom => "bathroom/radiator_thermostat_sonoff_v2",
    }
}

fn parse_report(device_id: &str, radiator: Radiator, payload: &str) -> anyhow::Result<ThermostatReport> {
    let payload: Z2mThermostatPayload = serde_json::from_str(payload)?;
    Ok(ThermostatReport {
        radiator,
        device_id: device_id.to_owned(),
        last_seen: payload.last_seen,
        system_mode: payload.system_mode,
        running_state: payload.running_state,
        valve_opening_degree: payload.valve_opening_degree,
        heating_valve_position: payload.heating_valve_position,
        occupied_heating_setpoint: payload.occupied_heating_setpoint,
        temperature_accuracy: payload.temperature_accuracy,
        local_temperature: payload.local_temperature,
        external_temperature_input: payload.external_temperature_input,
    })
}

#[derive(Debug, serde::Deserialize)]
struct Z2mThermostatPayload {
    system_mode: Option<String>,
    running_state: Option<String>,
    valve_opening_degree: Option<f64>,
    heating_valve_position: Option<f64>,
    occupied_heating_setpoint: f64,
    temperature_accuracy: f64,
    local_temperature: f64,
    external_temperature_input: f64,
    last_seen: DateTime,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThermostatMode {
    Off,
    Heat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermostatSettings {
    pub mode: ThermostatMode,
    pub occupied_heating_setpoint: f64,
    pub temperature_accuracy: f64,
    pub valve_position: f64,
}

impl ThermostatSettings {
    pub fn from_target(target: &ThermostatTarget) -> Self {
        match target {
            ThermostatTarget::Off => Self {
                mode: ThermostatMode::Off,
                occupied_heating_setpoint: 7.0,
                temperature_accuracy: -1.0,
                valve_position: 0.0,
            },
            ThermostatTarget::Heat {
                target_temperature,
                demand,
                ..
            } => {
                let temperature_accuracy =
                    round_to_one_decimal((target_temperature.to().0 - target_temperature.from().0).clamp(0.2, 1.0));
                Self {
                    mode: ThermostatMode::Heat,
                    occupied_heating_setpoint: target_temperature.to().0,
                    temperature_accuracy: -temperature_accuracy,
                    valve_position: demand.0.round(),
                }
            }
        }
    }

    pub fn from_report(report: &ThermostatReport) -> Option<Self> {
        let mode = match report.system_mode.as_deref()? {
            "off" => ThermostatMode::Off,
            "heat" => ThermostatMode::Heat,
            _ => return None,
        };
        let valve_position = if report.device_id.ends_with("v2") {
            report.heating_valve_position?
        } else {
            report.valve_opening_degree?
        };

        Some(Self {
            mode,
            occupied_heating_setpoint: report.occupied_heating_setpoint,
            temperature_accuracy: report.temperature_accuracy,
            valve_position,
        })
    }
}

pub fn heating_payload(device_id: &str, target: &ThermostatTarget) -> serde_json::Value {
    if device_id.ends_with("v2") {
        heating_payload_v2(target)
    } else {
        heating_payload_v1(target)
    }
}

fn heating_payload_v1(target: &ThermostatTarget) -> serde_json::Value {
    let settings = ThermostatSettings::from_target(target);
    match settings.mode {
        ThermostatMode::Off => json!({
            "system_mode": "off",
            "occupied_heating_setpoint": 7,
            "valve_opening_degree": 0,
            "valve_closing_degree": 100,
            "temperature_accuracy": -1,
        }),
        ThermostatMode::Heat => {
            let mut payload = json!({
                "occupied_heating_setpoint": json_no_fraction_if_zero(settings.occupied_heating_setpoint),
                "valve_opening_degree": settings.valve_position as i64,
                "valve_closing_degree": 100,
                "temperature_accuracy": json_no_fraction_if_zero(settings.temperature_accuracy),
            });
            if target_requests_start(target) {
                payload["system_mode"] = json!("heat");
            }
            payload
        }
    }
}

fn heating_payload_v2(target: &ThermostatTarget) -> serde_json::Value {
    let settings = ThermostatSettings::from_target(target);
    match settings.mode {
        ThermostatMode::Off => json!({
            "system_mode": "off",
            "occupied_heating_setpoint": 7,
            "idle_valve_position": 0,
            "heating_valve_position": 0,
            "temperature_accuracy": -1,
        }),
        ThermostatMode::Heat => {
            let mut payload = json!({
                "occupied_heating_setpoint": json_no_fraction_if_zero(settings.occupied_heating_setpoint),
                "idle_valve_position": 0,
                "heating_valve_position": settings.valve_position as i64,
                "temperature_accuracy": json_no_fraction_if_zero(settings.temperature_accuracy),
            });
            if target_requests_start(target) {
                payload["system_mode"] = json!("heat");
            }
            payload
        }
    }
}
fn target_requests_start(target: &ThermostatTarget) -> bool {
    matches!(
        target,
        ThermostatTarget::Heat {
            start_heating: true,
            ..
        }
    )
}

fn json_no_fraction_if_zero(value: f64) -> serde_json::Value {
    if value.fract() == 0.0 {
        serde_json::json!(value as i64)
    } else {
        serde_json::json!(value)
    }
}

fn record_executed(device_id: &str) {
    crate::observability::system_metric_increment("command_executed", &[("device_id", device_id), ("system", "Z2M")]);
}

fn emit_debug_metrics(device_id: &str, payload: &str, entity: ExternalId) {
    let parsed: HashMap<String, serde_json::Value> = match serde_json::from_str(payload) {
        Ok(parsed) => parsed,
        Err(error) => {
            tracing::error!("Error parsing Z2M thermostat metrics payload: {error:?}");
            return;
        }
    };

    for (key, value) in parsed {
        let value = if let Some(number) = value.as_number().and_then(|number| number.as_f64()) {
            Some(number)
        } else if let Some(boolean) = value.as_bool() {
            Some(if boolean { 1.0 } else { 0.0 })
        } else if let Some(text) = value.as_str() {
            match text.to_lowercase().as_str() {
                "off" | "unlock" | "idle" | "local_temperature" => Some(0.0),
                "on" | "heat" | "lock" => Some(1.0),
                "auto" => Some(2.0),
                "timer" => Some(3.0),
                "boost" => Some(5.0),
                "remote_temperature" => Some(1.0),
                "remote_source_offline" => Some(-1.0),
                _ if key == "last_seen" => DateTime::from_iso(text)
                    .ok()
                    .map(|date| date.elapsed().as_minutes_f64()),
                _ => None,
            }
        } else if value.is_null() {
            Some(-99.0)
        } else {
            None
        };

        if let Some(value) = value {
            crate::observability::system_metric_set(
                "z2m_state",
                value,
                &[
                    ("item", key.as_str()),
                    ("device_id", device_id),
                    ("entity", &entity.to_string()),
                ],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use assert_json_diff::assert_json_eq;

    use super::*;
    use crate::core::{range::Range, unit::Percent};

    #[test]
    fn heat_commands_preserve_the_on_amplitude_and_force_full_closing_v1() {
        for (demand, opening) in [(0.0, 0), (35.6, 36), (100.0, 100)] {
            let target = ThermostatTarget::Heat {
                target_temperature: Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
                demand: Percent(demand),
                start_heating: true,
            };

            assert_json_eq!(
                heating_payload_v1(&target),
                json!({
                    "system_mode": "heat",
                    "occupied_heating_setpoint": 20,
                    "valve_opening_degree": opening,
                    "valve_closing_degree": 100,
                    "temperature_accuracy": -0.4,
                })
            );
        }
    }

    #[test]
    fn heat_commands_preserve_the_on_amplitude_and_force_full_closing_v2() {
        for (demand, opening) in [(0.0, 0), (35.6, 36), (100.0, 100)] {
            let target = ThermostatTarget::Heat {
                target_temperature: Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
                demand: Percent(demand),
                start_heating: true,
            };

            assert_json_eq!(
                heating_payload_v2(&target),
                json!({
                    "system_mode": "heat",
                    "occupied_heating_setpoint": 20,
                    "idle_valve_position": 0,
                    "heating_valve_position": opening,
                    "temperature_accuracy": -0.4,
                })
            );
        }
    }

    #[test]
    fn heating_updates_without_a_start_request_omit_mode() {
        for demand in [0.0, 12.0, 35.6] {
            for device_id in ["thermostat", "thermostat_v2"] {
                let target = ThermostatTarget::Heat {
                    target_temperature: Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
                    demand: Percent(demand),
                    start_heating: false,
                };
                let expected = if device_id.ends_with("v2") {
                    json!({
                        "occupied_heating_setpoint": 20,
                        "idle_valve_position": 0,
                        "heating_valve_position": demand.round() as i64,
                        "temperature_accuracy": -0.4,
                    })
                } else {
                    json!({
                        "occupied_heating_setpoint": 20,
                        "valve_opening_degree": demand.round() as i64,
                        "valve_closing_degree": 100,
                        "temperature_accuracy": -0.4,
                    })
                };
                assert_json_eq!(heating_payload(device_id, &target), expected);
            }
        }
    }

    #[test]
    fn off_commands_force_complete_closing() {
        assert_json_eq!(
            heating_payload_v2(&ThermostatTarget::Off),
            json!({
                "system_mode": "off",
                "occupied_heating_setpoint": 7,
                "idle_valve_position": 0,
                "heating_valve_position": 0,
                "temperature_accuracy": -1,
            })
        );
    }
}
