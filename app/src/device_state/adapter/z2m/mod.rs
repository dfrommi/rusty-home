mod config;

use anyhow::Context;

use crate::core::DeviceConfig;
use crate::core::time::DateTime;
use crate::core::timeseries::DataPoint;
use crate::core::unit::{DegreeCelsius, KiloWattHours, Percent, Watt};
use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{
    CurrentPowerUsage, Opened, PowerAvailable, RelativeHumidity, Temperature, TotalEnergyConsumption,
};
use crate::device_state::{DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue};
use infrastructure::{Mqtt, MqttInMessage, MqttSubscription};

const AVAILABILITY_SOURCE: &str = "Z2M";

#[derive(Debug, Clone)]
pub enum Z2mChannel {
    ClimateSensor(Temperature, RelativeHumidity),
    ContactSensor(Opened),
    PowerPlug(CurrentPowerUsage, TotalEnergyConsumption, KiloWattHours, Option<PowerAvailable>),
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
