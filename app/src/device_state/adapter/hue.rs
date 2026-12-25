use super::{IncomingData, IncomingDataSource};
use crate::{
    client::homeassistant::{HueEvent, HueEvents},
    core::timeseries::DataPoint,
    device_state::{DeviceAvailabilityItem, DeviceStateValue, LastButtonPress},
    t,
};

pub struct HueIncomingDataSource(pub HueEvents);

impl IncomingDataSource for HueIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        vec![]
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        loop {
            let event = self.0.recv().await?;
            if is_bedframe_off(&event) {
                let now = t!(now);
                let value = DeviceStateValue::LastButtonPress(LastButtonPress::BedframeOff, now);
                return Some(vec![DataPoint::new(value, now).into()]);
            }
        }
    }
}

fn is_bedframe_off(event: &HueEvent) -> bool {
    event.device_id == "dimmer_bett_button"
        && event.subtype == 4
        && matches!(event.event_type.as_str(), "initial_press" | "repeat" | "long_press")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_bedframe_off_presses_and_holds() {
        let mut event = HueEvent {
            device_id: "dimmer_bett_button".into(),
            subtype: 4,
            event_type: String::new(),
        };
        for kind in ["initial_press", "repeat", "long_press"] {
            event.event_type = kind.into();
            assert!(is_bedframe_off(&event));
        }
        event.event_type = "long_release".into();
        assert!(!is_bedframe_off(&event));
        event.event_type = "initial_press".into();
        event.subtype = 1;
        assert!(!is_bedframe_off(&event));
        event.subtype = 4;
        event.device_id = "other".into();
        assert!(!is_bedframe_off(&event));
    }
}
