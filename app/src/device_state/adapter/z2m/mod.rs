mod config;

use crate::client::z2m::{self, ClimateSensor, ContactSensor, PowerPlug};

use crate::core::DeviceConfig;
use crate::core::time::DateTime;
use crate::core::timeseries::DataPoint;
use crate::core::unit::{DegreeCelsius, KiloWattHours, Percent, Watt};
use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{
    CurrentPowerUsage, Opened, PowerAvailable, RelativeHumidity, Temperature, TotalEnergyConsumption,
};
use crate::device_state::{DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue};

const AVAILABILITY_SOURCE: &str = "Z2M";

#[derive(Debug, Clone)]
pub enum Z2mChannel {
    ClimateSensor(Temperature, RelativeHumidity),
    ContactSensor(Opened),
    PowerPlug(CurrentPowerUsage, TotalEnergyConsumption, KiloWattHours, Option<PowerAvailable>),
}

pub struct Z2mIncomingDataSource {
    device_config: DeviceConfig<Z2mChannel>,
    reports: z2m::Reports,
}

impl Z2mIncomingDataSource {
    pub async fn new(client: &z2m::Z2mClient) -> anyhow::Result<Self> {
        let config = DeviceConfig::new(&config::default_z2m_state_config());

        Ok(Self {
            device_config: config,
            reports: client.subscribe_reports().await?,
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
            let msg = self.reports.recv().await?;
            let device_id = &msg.device_id;
            let Some(channels) = self.device_config.get_optional(device_id) else {
                continue;
            };

            if channels.is_empty() {
                continue;
            }

            tracing::debug!("Received Z2M event for devices {}: {:?}", device_id, channels);

            return Some(parse_configured_channels(channels, &msg));
        }
    }
}

fn parse_configured_channels(channels: &[Z2mChannel], msg: &z2m::Report) -> Vec<IncomingData> {
    let mut incoming_data = vec![];

    for channel in channels {
        match parse_z2m_channel(channel, msg) {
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

fn parse_z2m_channel(channel: &Z2mChannel, report: &z2m::Report) -> anyhow::Result<Vec<IncomingData>> {
    let device_id = &report.device_id;
    Ok(match channel {
        Z2mChannel::ClimateSensor(temperature, humidity) => {
            parse_climate_sensor(device_id, *temperature, *humidity, report.climate()?)
        }
        Z2mChannel::ContactSensor(opened) => parse_contact_sensor(device_id, *opened, report.contact()?),
        Z2mChannel::PowerPlug(power, energy, offset, available) => {
            parse_power_plug(device_id, *power, *energy, *offset, *available, report.power_plug()?)
        }
    })
}

fn parse_climate_sensor(
    device_id: &str,
    temperature: Temperature,
    humidity: RelativeHumidity,
    payload: ClimateSensor,
) -> Vec<IncomingData> {
    vec![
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
    ]
}

fn parse_contact_sensor(device_id: &str, opened: Opened, payload: ContactSensor) -> Vec<IncomingData> {
    vec![
        DataPoint::new(DeviceStateValue::Opened(opened, !payload.contact), payload.last_seen).into(),
        availability(device_id, payload.last_seen),
    ]
}

fn parse_power_plug(
    device_id: &str,
    power: CurrentPowerUsage,
    energy: TotalEnergyConsumption,
    energy_offset: KiloWattHours,
    power_available: Option<PowerAvailable>,
    payload: PowerPlug,
) -> Vec<IncomingData> {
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
                DeviceStateValue::PowerAvailable(power_available, payload.powered()),
                payload.last_seen,
            )
            .into(),
        );
    }

    items
}

fn availability(friendly_name: &str, last_seen: DateTime) -> IncomingData {
    DeviceAvailability {
        item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, friendly_name),
        last_seen,
        marked_offline: false,
    }
    .into()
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
    fn parse_error_in_one_channel_does_not_block_other_channels() {
        let msg = z2m::Report {
            device_id: "power/plug".to_string(),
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

        let values = state_values(parse_configured_channels(&channels, &msg));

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
