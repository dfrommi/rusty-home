use super::{IncomingData, IncomingDataSource};
use crate::{
    client::hue::{HueEvents, Resource},
    core::timeseries::DataPoint,
    device_state::{DeviceAvailabilityItem, DeviceStateValue, LastButtonPress, PowerAvailable},
    t,
};

const HUE_GO: &str = "6ea78f0d-1ecf-4b15-aba6-e595e1611861";
const BEDFRAME_OFF: &str = "211c60fe-1c51-4165-915f-e49cf42e52ba";

pub struct HueIncomingDataSource(pub HueEvents);

impl IncomingDataSource for HueIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        vec![]
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        Some(self.0.recv().await.into_iter().filter_map(map_resource).collect())
    }
}

fn map_resource(resource: Resource) -> Option<IncomingData> {
    let now = t!(now);
    let value = match resource {
        Resource::Light { id, on: Some(power) } if id == HUE_GO => {
            DeviceStateValue::PowerAvailable(PowerAvailable::LivingRoomNotificationLight, power.on)
        }
        Resource::Button {
            id,
            button: Some(button),
        } if id == BEDFRAME_OFF => {
            let event = button.button_report.map(|report| report.event).or(button.last_event)?;
            if !matches!(event.as_str(), "initial_press" | "repeat" | "long_press") {
                return None;
            }
            DeviceStateValue::LastButtonPress(LastButtonPress::BedframeOff, now)
        }
        _ => return None,
    };
    Some(DataPoint::new(value, now).into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn map(payload: Value) -> Option<DeviceStateValue> {
        match map_resource(serde_json::from_value(payload).unwrap())? {
            IncomingData::StateValue(point) => Some(point.value),
            _ => None,
        }
    }

    #[test]
    fn accepts_only_bedframe_off_presses_and_holds() {
        for event in ["initial_press", "repeat", "long_press"] {
            let payload = json!({"type":"button","id":BEDFRAME_OFF,"button":{"button_report":{"event":event}}});
            assert!(matches!(
                map(payload),
                Some(DeviceStateValue::LastButtonPress(LastButtonPress::BedframeOff, _))
            ));
        }
        for (id, event) in [
            (BEDFRAME_OFF, "short_release"),
            (BEDFRAME_OFF, "long_release"),
            ("other", "initial_press"),
        ] {
            assert!(map(json!({"type":"button","id":id,"button":{"last_event":event}})).is_none());
        }
    }

    #[test]
    fn only_explicit_hue_go_power_changes_affect_notification_state() {
        assert!(matches!(
            map(json!({"type":"light","id":HUE_GO,"on":{"on":false}})),
            Some(DeviceStateValue::PowerAvailable(
                PowerAvailable::LivingRoomNotificationLight,
                false
            ))
        ));
        assert!(map(json!({"type":"light","id":HUE_GO,"dimming":{"brightness":50}})).is_none());
        assert!(map(json!({"type":"light","id":"other","on":{"on":true}})).is_none());
    }
}
