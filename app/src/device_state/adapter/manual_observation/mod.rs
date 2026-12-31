use crate::core::domain::Radiator;
use crate::core::time::DateTime;
use crate::core::timeseries::DataPoint;
use crate::core::unit::HeatingUnit;
use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue, TotalRadiatorConsumption};
use infrastructure::EventListener;

use crate::manual_observation::{EnergyMeterTarget, HeatingTotal, ManualObservationEvent};

const AVAILABILITY_SOURCE: &str = "EnergyMeter";

pub struct ManualObservationIncomingDataSource {
    rx: EventListener<ManualObservationEvent>,
}

impl ManualObservationIncomingDataSource {
    pub fn new(rx: EventListener<ManualObservationEvent>) -> Self {
        Self { rx }
    }
}

impl IncomingDataSource for ManualObservationIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        EnergyMeterTarget::variants()
            .iter()
            .map(|target| DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, target.ext_id().variant_name().to_string()))
            .collect()
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        loop {
            let event = self.rx.recv().await?;
            if let Some(total) = event.heating_total {
                let timestamp = total.timestamp;
                return Some(vec![
                    IncomingData::StateValue(DataPoint::new((&total).into(), timestamp)),
                    availability(&total, timestamp),
                ]);
            }
            tracing::trace!(kind = %event.observation.kind, "Observation has no device state mapping");
        }
    }
}

fn availability(reading: &HeatingTotal, last_seen: DateTime) -> IncomingData {
    let target = EnergyMeterTarget::Heating(reading.radiator);

    DeviceAvailability {
        item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, target.ext_id().variant_name().to_string()),
        last_seen,
        marked_offline: false,
    }
    .into()
}

impl From<&HeatingTotal> for DeviceStateValue {
    fn from(val: &HeatingTotal) -> Self {
        DeviceStateValue::TotalRadiatorConsumption(
            match val.radiator {
                Radiator::LivingRoomBig => TotalRadiatorConsumption::LivingRoomBig,
                Radiator::LivingRoomSmall => TotalRadiatorConsumption::LivingRoomSmall,
                Radiator::Bedroom => TotalRadiatorConsumption::Bedroom,
                Radiator::Kitchen => TotalRadiatorConsumption::Kitchen,
                Radiator::RoomOfRequirements => TotalRadiatorConsumption::RoomOfRequirements,
                Radiator::Bathroom => TotalRadiatorConsumption::Bathroom,
            },
            HeatingUnit(val.value),
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use infrastructure::event_channel;

    #[tokio::test]
    async fn cumulative_reading_is_mapped_without_changing_its_value_or_timestamp() {
        let (tx, rx) = event_channel(8, "test");
        let mut ds = ManualObservationIncomingDataSource::new(rx);
        let timestamp = DateTime::from_static_iso("2025-01-01T12:00:00Z");

        let observation = crate::manual_observation::ManualObservation {
            kind: "heating".into(),
            name: Some("bedroom".into()),
            value: 12.5.into(),
            timestamp,
            sender: "test".into(),
            unit: None,
            context: None,
        };
        tx.send(ManualObservationEvent {
            observation: crate::manual_observation::ManualObservation {
                kind: "note".into(),
                ..observation.clone()
            },
            heating_total: None,
        });
        tx.send(ManualObservationEvent {
            observation,
            heating_total: Some(HeatingTotal {
                radiator: Radiator::Bedroom,
                value: 312.5,
                timestamp,
            }),
        });

        let updates = ds.recv_multi().await.expect("energy meter source closed");

        assert_eq!(updates.len(), 2);
        match &updates[0] {
            IncomingData::StateValue(dp) => {
                assert_eq!(
                    dp.value,
                    DeviceStateValue::TotalRadiatorConsumption(TotalRadiatorConsumption::Bedroom, HeatingUnit(312.5))
                );
                assert_eq!(dp.timestamp, timestamp);
            }
            IncomingData::ItemAvailability(_) => panic!("expected state value"),
        }
        match &updates[1] {
            IncomingData::ItemAvailability(availability) => {
                assert_eq!(availability.item.source, AVAILABILITY_SOURCE);
                assert_eq!(availability.item.item, "heating::bedroom");
                assert_eq!(availability.last_seen, timestamp);
                assert!(!availability.marked_offline);
            }
            IncomingData::StateValue(_) => panic!("expected availability"),
        }
    }
}
