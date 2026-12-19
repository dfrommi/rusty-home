mod config;

use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{
    CurrentPowerUsage, DeviceAvailability, DeviceAvailabilityItem, PowerAvailable, TotalEnergyConsumption,
};

use crate::core::DeviceConfig;

use crate::client::tasmota::{TasmotaClient, Telemetry, TelemetrySubscription, TelemetryValue};
use crate::core::timeseries::DataPoint;
use crate::core::unit::{KiloWattHours, Watt};
use crate::device_state::DeviceStateValue;
use crate::t;

const AVAILABILITY_SOURCE: &str = "Tasmota";

#[derive(Debug, Clone)]
pub enum TasmotaChannel {
    EnergyMeter(CurrentPowerUsage, TotalEnergyConsumption),
    PowerToggle(PowerAvailable),
}

pub struct TasmotaIncomingDataSource {
    device_config: DeviceConfig<TasmotaChannel>,
    telemetry: TelemetrySubscription,
}

impl TasmotaIncomingDataSource {
    pub async fn new(client: &TasmotaClient) -> anyhow::Result<Self> {
        let config = DeviceConfig::new(&config::default_tasmota_state_config());

        Ok(Self {
            device_config: config,
            telemetry: client.subscribe_telemetry().await?,
        })
    }
}

impl IncomingDataSource for TasmotaIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        self.device_config
            .keys()
            .map(|item| DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, item))
            .collect()
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        loop {
            let msg = self.telemetry.recv().await?;
            let device_id = &msg.device_id;
            let Some(channels) = self.device_config.get_optional(device_id) else {
                continue;
            };

            if channels.is_empty() {
                continue;
            }

            tracing::debug!("Received Tasmota event for devices {}: {:?}", device_id, channels);

            return Some(parse_configured_channels(channels, &msg));
        }
    }
}

fn parse_configured_channels(channels: &[TasmotaChannel], msg: &Telemetry) -> Vec<IncomingData> {
    // Tasmota timestamps lack a time zone. These messages are not retained, so use receipt time.
    let timestamp = t!(now);
    let mut items = Vec::new();
    for channel in channels {
        match (channel, &msg.value) {
            (TasmotaChannel::EnergyMeter(power, energy), TelemetryValue::Energy(report)) => {
                items.push(
                    DataPoint::new(DeviceStateValue::CurrentPowerUsage(*power, Watt(report.power)), timestamp).into(),
                );
                items.push(
                    DataPoint::new(
                        DeviceStateValue::TotalEnergyConsumption(*energy, KiloWattHours(report.total)),
                        timestamp,
                    )
                    .into(),
                );
            }
            (TasmotaChannel::PowerToggle(powered), TelemetryValue::Power(on)) => {
                items.push(DataPoint::new(DeviceStateValue::PowerAvailable(*powered, *on), timestamp).into());
            }
            _ => continue,
        }
        items.push(
            DeviceAvailability {
                item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, &msg.device_id),
                last_seen: timestamp,
                marked_offline: false,
            }
            .into(),
        );
    }
    items
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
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

    fn availabilities(items: Vec<IncomingData>) -> Vec<DeviceAvailability> {
        items
            .into_iter()
            .filter_map(|item| match item {
                IncomingData::StateValue(_) => None,
                IncomingData::ItemAvailability(availability) => Some(availability),
            })
            .collect()
    }

    #[test]
    fn parses_configured_power_channel_after_noop_channel() {
        let msg = Telemetry {
            device_id: "irheater".to_owned(),
            value: TelemetryValue::Power(true),
        };
        let channels = vec![
            TasmotaChannel::EnergyMeter(CurrentPowerUsage::InfraredHeater, TotalEnergyConsumption::InfraredHeater),
            TasmotaChannel::PowerToggle(PowerAvailable::InfraredHeater),
        ];

        let values = state_values(parse_configured_channels(&channels, &msg));

        assert_eq!(
            values,
            vec![DeviceStateValue::PowerAvailable(PowerAvailable::InfraredHeater, true)]
        );

        let items = parse_configured_channels(&channels, &msg);
        let availabilities = availabilities(items);
        assert_eq!(availabilities.len(), 1);
        assert_eq!(availabilities[0].item.source, AVAILABILITY_SOURCE);
        assert_eq!(availabilities[0].item.item, "irheater");
        assert!(!availabilities[0].marked_offline);
    }

    #[test]
    fn ignores_irrelevant_topic_channel_combinations() {
        let power = Telemetry {
            device_id: "irheater".to_owned(),
            value: TelemetryValue::Power(true),
        };
        let energy = Telemetry {
            device_id: "irheater".to_owned(),
            value: TelemetryValue::Energy(crate::client::tasmota::EnergyReport {
                power: 1.0,
                total: 6.096,
            }),
        };
        assert!(
            parse_configured_channels(&[TasmotaChannel::PowerToggle(PowerAvailable::InfraredHeater)], &energy)
                .is_empty()
        );
        assert!(
            parse_configured_channels(
                &[TasmotaChannel::EnergyMeter(
                    CurrentPowerUsage::InfraredHeater,
                    TotalEnergyConsumption::InfraredHeater
                )],
                &power
            )
            .is_empty()
        );
    }
}
