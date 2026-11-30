mod config;

use std::collections::HashMap;

use anyhow::Context;

use crate::core::DeviceConfig;
use crate::core::domain::Radiator;
use crate::core::id::ExternalId;
use crate::core::time::DateTime;
use crate::core::timeseries::DataPoint;
use crate::core::unit::{DegreeCelsius, KiloWattHours, Percent, Watt};
use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{
    DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue, HeatingDemand, HeatingDemandLimit, HeatingEnabled,
    PowerAvailable, SetPoint, Temperature,
};
use infrastructure::{Mqtt, MqttInMessage, MqttSubscription};

use crate::device_state::{CurrentPowerUsage, Opened, RelativeHumidity, TotalEnergyConsumption};

const AVAILABILITY_SOURCE: &str = "Z2M";

#[derive(Debug, Clone)]
pub enum Z2mChannel {
    ClimateSensor(Temperature, RelativeHumidity),
    ContactSensor(Opened),
    PowerPlug(CurrentPowerUsage, TotalEnergyConsumption, KiloWattHours, Option<PowerAvailable>),
    SonoffThermostat(Radiator),
}

pub struct Z2mIncomingDataSource {
    device_config: DeviceConfig<Z2mChannel>,
    mqtt_receiver: MqttSubscription,
}

impl Z2mIncomingDataSource {
    pub async fn new(mqtt_client: &mut Mqtt, event_topic: &str) -> anyhow::Result<Self> {
        let config = DeviceConfig::new(&config::default_z2m_state_config());
        let rx = mqtt_client
            .subscribe(event_topic, "#")
            .await
            .context("Error subscribing to Z2M MQTT topics")?;

        Ok(Self {
            device_config: config,
            mqtt_receiver: rx,
        })
    }
}

impl IncomingDataSource for Z2mIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        self.device_config
            .keys()
            .map(|item| DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, item))
            .collect()
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        loop {
            let msg = self.mqtt_receiver.recv().await?;

            let Some(device_id) = z2m_device_id(&msg) else {
                continue;
            };

            let Some(channels) = self.device_config.get_optional(&device_id) else {
                continue;
            };

            if channels.is_empty() {
                continue;
            }

            tracing::debug!("Received Z2M event for devices {}: {:?}", device_id, channels);

            return Some(parse_configured_channels(&device_id, channels, &msg));
        }
    }
}

fn z2m_device_id(msg: &MqttInMessage) -> Option<String> {
    //Command topics end with /set and should be ignored. State not yet applied
    if msg.topic.ends_with("/set") {
        return None;
    }

    Some(msg.topic.clone())
}

fn parse_configured_channels(device_id: &str, channels: &[Z2mChannel], msg: &MqttInMessage) -> Vec<IncomingData> {
    let mut incoming_data = vec![];

    for channel in channels {
        match parse_z2m_channel(device_id, channel, &msg.payload) {
            Ok(events) => incoming_data.extend(events),
            Err(e) => {
                tracing::error!(
                    "Error parsing Z2M event for channel {:?} with payload {:?}: {:?}",
                    channel,
                    msg,
                    e
                );
            }
        }
    }

    incoming_data
}

fn parse_z2m_channel(device_id: &str, channel: &Z2mChannel, payload: &str) -> anyhow::Result<Vec<IncomingData>> {
    match channel {
        Z2mChannel::ClimateSensor(temperature, humidity) => {
            parse_climate_sensor(device_id, *temperature, *humidity, payload)
        }
        Z2mChannel::ContactSensor(opened) => parse_contact_sensor(device_id, *opened, payload),
        Z2mChannel::PowerPlug(power, energy, energy_offset, power_available) => {
            parse_power_plug(device_id, *power, *energy, *energy_offset, *power_available, payload)
        }
        Z2mChannel::SonoffThermostat(thermostat) => {
            emit_debug_metrics(device_id, payload, thermostat.ext_id());
            parse_sonoff_thermostat(device_id, *thermostat, payload)
        }
    }
}

fn parse_climate_sensor(
    device_id: &str,
    temperature: Temperature,
    humidity: RelativeHumidity,
    payload: &str,
) -> anyhow::Result<Vec<IncomingData>> {
    let payload: ClimateSensor = serde_json::from_str(payload)?;

    Ok(vec![
        DataPoint::new(
            DeviceStateValue::Temperature(temperature, DegreeCelsius(payload.temperature)),
            payload.last_seen,
        )
        .into(),
        DataPoint::new(
            DeviceStateValue::RelativeHumidity(humidity, Percent(payload.humidity)),
            payload.last_seen,
        )
        .into(),
        availability(device_id, payload.last_seen),
    ])
}

fn parse_contact_sensor(device_id: &str, opened: Opened, payload: &str) -> anyhow::Result<Vec<IncomingData>> {
    let payload: ContactSensor = serde_json::from_str(payload)?;

    Ok(vec![
        DataPoint::new(DeviceStateValue::Opened(opened, !payload.contact), payload.last_seen).into(),
        availability(device_id, payload.last_seen),
    ])
}

fn parse_power_plug(
    device_id: &str,
    power: CurrentPowerUsage,
    energy: TotalEnergyConsumption,
    energy_offset: KiloWattHours,
    power_available: Option<PowerAvailable>,
    payload: &str,
) -> anyhow::Result<Vec<IncomingData>> {
    let payload: PowerPlug = serde_json::from_str(payload)?;
    let mut items = vec![
        DataPoint::new(
            DeviceStateValue::CurrentPowerUsage(power, Watt(payload.current_power_w)),
            payload.last_seen,
        )
        .into(),
        DataPoint::new(
            DeviceStateValue::TotalEnergyConsumption(energy, KiloWattHours(payload.total_energy_kwh) + energy_offset),
            payload.last_seen,
        )
        .into(),
        availability(device_id, payload.last_seen),
    ];

    if let Some(power_available) = power_available {
        items.push(
            DataPoint::new(
                DeviceStateValue::PowerAvailable(power_available, payload.state == "ON"),
                payload.last_seen,
            )
            .into(),
        );
    }

    Ok(items)
}

fn parse_sonoff_thermostat(device_id: &str, thermostat: Radiator, payload: &str) -> anyhow::Result<Vec<IncomingData>> {
    let payload: SonoffThermostatPayload = serde_json::from_str(payload)?;

    let mut result = vec![
        DataPoint::new(
            DeviceStateValue::Temperature(
                Temperature::ThermostatOnDevice(thermostat),
                DegreeCelsius(payload.local_temperature),
            ),
            payload.last_seen,
        )
        .into(),
        DataPoint::new(
            DeviceStateValue::Temperature(
                Temperature::ThermostatExternalInput(thermostat),
                DegreeCelsius(payload.external_temperature_input),
            ),
            payload.last_seen,
        )
        .into(),
        availability(device_id, payload.last_seen),
    ];

    let (setpoint_lower, setpoint_upper, demand_upper, heating_demand) = match thermostat {
        Radiator::LivingRoomBig => (
            SetPoint::LivingRoomBigLower,
            SetPoint::LivingRoomBig,
            HeatingDemandLimit::LivingRoomBigUpper,
            HeatingDemand::LivingRoomBig,
        ),
        Radiator::LivingRoomSmall => (
            SetPoint::LivingRoomSmallLower,
            SetPoint::LivingRoomSmall,
            HeatingDemandLimit::LivingRoomSmallUpper,
            HeatingDemand::LivingRoomSmall,
        ),
        Radiator::Bedroom => (
            SetPoint::BedroomLower,
            SetPoint::Bedroom,
            HeatingDemandLimit::BedroomUpper,
            HeatingDemand::Bedroom,
        ),
        Radiator::Kitchen => (
            SetPoint::KitchenLower,
            SetPoint::Kitchen,
            HeatingDemandLimit::KitchenUpper,
            HeatingDemand::Kitchen,
        ),
        Radiator::RoomOfRequirements => (
            SetPoint::RoomOfRequirementsLower,
            SetPoint::RoomOfRequirements,
            HeatingDemandLimit::RoomOfRequirementsUpper,
            HeatingDemand::RoomOfRequirements,
        ),
        Radiator::Bathroom => (
            SetPoint::BathroomLower,
            SetPoint::Bathroom,
            HeatingDemandLimit::BathroomUpper,
            HeatingDemand::Bathroom,
        ),
    };

    if let Some(mode) = payload.system_mode.as_deref() {
        result.push(
            DataPoint::new(
                DeviceStateValue::HeatingEnabled(HeatingEnabled::Radiator(thermostat), mode == "heat"),
                payload.last_seen,
            )
            .into(),
        );
    }

    let is_off = payload.system_mode.as_deref() == Some("off");
    let (setpoint_lower_value, setpoint_upper_value) = if is_off {
        (DegreeCelsius(0.0), DegreeCelsius(0.0))
    } else {
        (
            DegreeCelsius(payload.occupied_heating_setpoint + payload.temperature_accuracy),
            DegreeCelsius(payload.occupied_heating_setpoint),
        )
    };

    result.push(
        DataPoint::new(
            DeviceStateValue::SetPoint(setpoint_upper, setpoint_upper_value),
            payload.last_seen,
        )
        .into(),
    );

    result.push(
        DataPoint::new(
            DeviceStateValue::SetPoint(setpoint_lower, setpoint_lower_value),
            payload.last_seen,
        )
        .into(),
    );

    let mut max_valve_position = None;

    if let Some(valve_opening_degree) = payload.valve_opening_degree {
        max_valve_position = Some(valve_opening_degree);
    }

    if let Some(heating_valve_position) = payload.heating_valve_position {
        max_valve_position = Some(heating_valve_position);
    }

    if let Some(max_valve_position) = max_valve_position {
        result.push(
            DataPoint::new(
                DeviceStateValue::HeatingDemandLimit(demand_upper, Percent(max_valve_position).clamp()),
                payload.last_seen,
            )
            .into(),
        );
    }

    if let Some(running_state) = payload.running_state
        && let Some(max_valve_position) = max_valve_position
    {
        let heating_demand_value = match running_state.as_str() {
            "idle" => Some(0.0),
            "heat" => Some(max_valve_position),
            _ => None,
        };

        if let Some(heating_demand_value) = heating_demand_value {
            result.push(
                DataPoint::new(
                    DeviceStateValue::HeatingDemand(heating_demand, Percent(heating_demand_value).clamp()),
                    payload.last_seen,
                )
                .into(),
            );
        }
    }

    Ok(result)
}

fn availability(friendly_name: &str, last_seen: DateTime) -> IncomingData {
    DeviceAvailability {
        item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, friendly_name),
        last_seen,
        marked_offline: false,
    }
    .into()
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ClimateSensor {
    temperature: f64,
    humidity: f64,
    last_seen: DateTime,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct ContactSensor {
    contact: bool,
    last_seen: DateTime,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct PowerPlug {
    #[serde(rename = "power")]
    current_power_w: f64,
    #[serde(rename = "energy")]
    total_energy_kwh: f64,
    state: String,
    last_seen: DateTime,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct SonoffThermostatPayload {
    system_mode: Option<String>,
    running_state: Option<String>,
    valve_opening_degree: Option<f64>,
    heating_valve_position: Option<f64>,
    occupied_heating_setpoint: f64,
    temperature_accuracy: f64, //negative
    local_temperature: f64,
    external_temperature_input: f64,
    last_seen: DateTime,
}

fn emit_debug_metrics(device_id: &str, payload: &str, entity: ExternalId) {
    let parsed: HashMap<String, serde_json::Value> = match serde_json::from_str(payload) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("Error parsing Sonoff thermostat payload for debug metrics: {:?}", e);
            return;
        }
    };

    const METRIC_NAME: &str = "z2m_state";

    for (key, value) in parsed {
        let f_value = if let Some(num) = value.as_number().and_then(|n| n.as_f64()) {
            Some(num)
        } else if let Some(b) = value.as_bool() {
            Some(if b { 1.0 } else { 0.0 })
        } else if let Some(s) = value.as_str() {
            match s.to_lowercase().as_str() {
                "off" | "unlock" | "idle" | "local_temperature" => Some(0.0),
                "on" | "heat" | "lock" => Some(1.0),
                "auto" => Some(2.0),
                "timer" => Some(3.0),
                "boost" => Some(5.0),
                "remote_temperature" => Some(1.0),
                "remote_source_offline" => Some(-1.0),
                _ if key == "last_seen" => DateTime::from_iso(s).ok().map(|dt| dt.elapsed().as_minutes_f64()),
                _ => None,
            }
        } else if value.is_null() {
            Some(-99.0)
        } else {
            None
        };

        if let Some(f_value) = f_value {
            crate::observability::system_metric_set(
                METRIC_NAME,
                f_value,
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
    use super::*;

    fn state_values(items: Vec<IncomingData>) -> Vec<DeviceStateValue> {
        items
            .into_iter()
            .filter_map(|item| match item {
                IncomingData::StateValue(data_point) => Some(data_point.value),
                IncomingData::ItemAvailability(_) => None,
            })
            .collect()
    }

    #[test]
    fn sonoff_reports_only_the_on_amplitude_without_requiring_closing_feedback() -> anyhow::Result<()> {
        let mut payload = serde_json::json!({
            "system_mode": "heat",
            "valve_opening_degree": 35,
            "occupied_heating_setpoint": 20,
            "temperature_accuracy": -0.4,
            "local_temperature": 22,
            "external_temperature_input": 19,
            "last_seen": "2026-01-01T12:00:00Z",
        });
        let radiators = [
            (Radiator::LivingRoomBig, HeatingDemandLimit::LivingRoomBigUpper),
            (Radiator::LivingRoomSmall, HeatingDemandLimit::LivingRoomSmallUpper),
            (Radiator::Bedroom, HeatingDemandLimit::BedroomUpper),
            (Radiator::Kitchen, HeatingDemandLimit::KitchenUpper),
            (Radiator::RoomOfRequirements, HeatingDemandLimit::RoomOfRequirementsUpper),
            (Radiator::Bathroom, HeatingDemandLimit::BathroomUpper),
        ];

        for closing_degree in [None, Some(83)] {
            if let Some(closing_degree) = closing_degree {
                payload["valve_closing_degree"] = closing_degree.into();
            }
            for (radiator, expected_id) in radiators {
                let values = state_values(parse_sonoff_thermostat("radiator", radiator, &payload.to_string())?);
                let demands: Vec<_> = values
                    .into_iter()
                    .filter(|value| matches!(value, DeviceStateValue::HeatingDemandLimit(_, _)))
                    .collect();

                assert_eq!(demands, vec![DeviceStateValue::HeatingDemandLimit(expected_id, Percent(35.0))]);
            }
        }
        Ok(())
    }

    #[test]
    fn heating_enabled_comes_from_reported_mode_not_active_demand() -> anyhow::Result<()> {
        for radiator in Radiator::variants() {
            for mode in ["heat", "off", "unexpected"] {
                for running_state in ["idle", "heat"] {
                    let payload = serde_json::json!({
                        "system_mode": mode,
                        "running_state": running_state,
                        "heating_valve_position": 12,
                        "occupied_heating_setpoint": 20,
                        "temperature_accuracy": -0.4,
                        "local_temperature": 22,
                        "external_temperature_input": 19,
                        "last_seen": "2026-01-01T12:00:00Z",
                    });
                    let values = state_values(parse_sonoff_thermostat("radiator", *radiator, &payload.to_string())?);
                    assert!(values.contains(&DeviceStateValue::HeatingEnabled(
                        HeatingEnabled::Radiator(*radiator),
                        mode == "heat",
                    )));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn missing_mode_does_not_invent_heating_enabled_feedback() -> anyhow::Result<()> {
        let payload = serde_json::json!({
            "heating_valve_position": 12,
            "occupied_heating_setpoint": 20,
            "temperature_accuracy": -0.4,
            "local_temperature": 22,
            "external_temperature_input": 19,
            "last_seen": "2026-01-01T12:00:00Z",
        });
        let values = state_values(parse_sonoff_thermostat("radiator", Radiator::Kitchen, &payload.to_string())?);
        assert!(
            !values
                .iter()
                .any(|value| matches!(value, DeviceStateValue::HeatingEnabled(_, _)))
        );
        Ok(())
    }

    #[test]
    fn ignores_command_topics() {
        let msg = MqttInMessage {
            topic: "living_room/sensor/set".to_string(),
            payload: "{}".to_string(),
        };

        assert!(z2m_device_id(&msg).is_none());
    }

    #[test]
    fn parse_error_in_one_channel_does_not_block_other_channels() {
        let msg = MqttInMessage {
            topic: "power/plug".to_string(),
            payload: r#"{
                "power": 42.0,
                "energy": 10.5,
                "state": "ON",
                "last_seen": "2025-01-01T00:00:00+00:00"
            }"#
            .to_string(),
        };
        let channels = vec![
            Z2mChannel::ContactSensor(Opened::KitchenWindow),
            Z2mChannel::PowerPlug(
                CurrentPowerUsage::Kettle,
                TotalEnergyConsumption::Kettle,
                KiloWattHours(1.0),
                Some(PowerAvailable::InfraredHeater),
            ),
        ];

        let values = state_values(parse_configured_channels("power/plug", &channels, &msg));

        assert_eq!(
            values,
            vec![
                DeviceStateValue::CurrentPowerUsage(CurrentPowerUsage::Kettle, Watt(42.0)),
                DeviceStateValue::TotalEnergyConsumption(TotalEnergyConsumption::Kettle, KiloWattHours(11.5)),
                DeviceStateValue::PowerAvailable(PowerAvailable::InfraredHeater, true),
            ]
        );
    }
}
