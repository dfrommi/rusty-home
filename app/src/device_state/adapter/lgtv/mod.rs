use crate::client::lgtv::{LgTvClient, State, StateSubscription};

use crate::core::timeseries::DataPoint;
use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue, EnergySaving, PowerAvailable};
use crate::t;

const AVAILABILITY_SOURCE: &str = "LGTV";

pub struct LgtvIncomingDataSource {
    device_id: String,
    states: StateSubscription,
}

impl LgtvIncomingDataSource {
    pub async fn new(client: &LgTvClient) -> anyhow::Result<Self> {
        Ok(Self {
            device_id: client.device_id().to_owned(),
            states: client.subscribe_state().await?,
        })
    }
}

impl IncomingDataSource for LgtvIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        vec![DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, self.device_id.clone())]
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        Some(map_state(&self.device_id, self.states.recv().await?))
    }
}

fn map_state(device_id: &str, state: State) -> Vec<IncomingData> {
    let timestamp = t!(now);
    let state = match state {
        State::EnergySaving(enabled) => DeviceStateValue::EnergySaving(EnergySaving::LivingRoomTv, enabled),
        State::SystemOn(powered) => DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomTv, powered),
        State::PiccapPower(powered) => DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomTvAmbilight, powered),
    };
    vec![
        DataPoint::new(state, timestamp).into(),
        DeviceAvailability {
            item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, device_id),
            last_seen: timestamp,
            marked_offline: false,
        }
        .into(),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn state_value(data: Vec<IncomingData>) -> DeviceStateValue {
        match data.into_iter().next().expect("expected state value") {
            IncomingData::StateValue(data_point) => data_point.value,
            IncomingData::ItemAvailability(_) => panic!("expected state value"),
        }
    }

    fn availability(data: Vec<IncomingData>) -> DeviceAvailability {
        match data.into_iter().nth(1).expect("expected availability") {
            IncomingData::ItemAvailability(availability) => availability,
            IncomingData::StateValue(_) => panic!("expected availability"),
        }
    }

    #[test]
    fn parses_energy_saving_values() {
        assert_eq!(
            state_value(map_state("lgtv", State::EnergySaving(true))),
            DeviceStateValue::EnergySaving(EnergySaving::LivingRoomTv, true)
        );
        assert_eq!(
            state_value(map_state("lgtv", State::EnergySaving(false))),
            DeviceStateValue::EnergySaving(EnergySaving::LivingRoomTv, false)
        );
    }

    #[test]
    fn parses_system_power_values() {
        assert_eq!(
            state_value(map_state("lgtv", State::SystemOn(true))),
            DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomTv, true)
        );
        assert_eq!(
            state_value(map_state("lgtv", State::SystemOn(false))),
            DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomTv, false)
        );

        let availability = availability(map_state("lgtv", State::SystemOn(false)));
        assert_eq!(availability.item.source, AVAILABILITY_SOURCE);
        assert_eq!(availability.item.item, "lgtv");
        assert!(!availability.marked_offline);
    }

    #[test]
    fn parses_piccap_power_values_as_ambilight_power() {
        assert_eq!(
            state_value(map_state("lgtv", State::PiccapPower(true))),
            DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomTvAmbilight, true)
        );
        assert_eq!(
            state_value(map_state("lgtv", State::PiccapPower(false))),
            DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomTvAmbilight, false)
        );
    }
}
