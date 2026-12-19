mod config;

use crate::client::homeassistant::{HomeAssistantClient, HueEvents};
use crate::{
    core::DeviceConfig,
    trigger::{DimmerSwitchButtonPress, RemoteTrigger, RemoteTriggerTarget},
};

pub struct HomeAssistantRemoteIncomingDataSource {
    device_config: DeviceConfig<RemoteTriggerTarget>,
    events: HueEvents,
}

impl HomeAssistantRemoteIncomingDataSource {
    pub async fn new(client: &HomeAssistantClient) -> anyhow::Result<Self> {
        Ok(Self {
            device_config: DeviceConfig::new(&config::default_ha_remote_config()),
            events: client.subscribe_hue_events().await?,
        })
    }

    pub async fn recv_multi(&mut self) -> Option<Vec<RemoteTrigger>> {
        loop {
            let event = self.events.recv().await?;
            let Some(targets) = self.device_config.get_optional(&event.device_id) else {
                continue;
            };

            let Some(button_press) = parse_button_press(&event.event_type, event.subtype) else {
                continue;
            };

            return Some(
                targets
                    .iter()
                    .filter_map(|target| match target {
                        RemoteTriggerTarget::BedframeRemote => {
                            Some(RemoteTrigger::BedframeRemote(button_press.clone()))
                        }
                        RemoteTriggerTarget::BedroomDoorRemote => None,
                    })
                    .collect(),
            );
        }
    }
}

fn parse_button_press(event_type: &str, subtype: u8) -> Option<DimmerSwitchButtonPress> {
    let button_press = match subtype {
        1 => DimmerSwitchButtonPress::SingleOn,
        2 => DimmerSwitchButtonPress::SingleDimUp,
        3 => DimmerSwitchButtonPress::SingleDimDown,
        4 => DimmerSwitchButtonPress::SingleOff,
        _ => return None,
    };

    match event_type {
        "initial_press" => Some(button_press),
        "repeat" | "long_press" => Some(to_hold(button_press)),
        "short_release" | "long_release" => None,
        _ => None,
    }
}

fn to_hold(button_press: DimmerSwitchButtonPress) -> DimmerSwitchButtonPress {
    match button_press {
        DimmerSwitchButtonPress::SingleOn => DimmerSwitchButtonPress::HoldOn,
        DimmerSwitchButtonPress::SingleDimUp => DimmerSwitchButtonPress::HoldDimUp,
        DimmerSwitchButtonPress::SingleDimDown => DimmerSwitchButtonPress::HoldDimDown,
        DimmerSwitchButtonPress::SingleOff => DimmerSwitchButtonPress::HoldOff,
        _ => button_press,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_initial_press_to_single_button_press() {
        assert!(matches!(
            parse_button_press("initial_press", 4),
            Some(DimmerSwitchButtonPress::SingleOff)
        ));
        assert!(matches!(
            parse_button_press("initial_press", 2),
            Some(DimmerSwitchButtonPress::SingleDimUp)
        ));
    }

    #[test]
    fn maps_hold_events_to_hold_button_press() {
        assert!(matches!(parse_button_press("repeat", 1), Some(DimmerSwitchButtonPress::HoldOn)));
        assert!(matches!(
            parse_button_press("long_press", 3),
            Some(DimmerSwitchButtonPress::HoldDimDown)
        ));
    }

    #[test]
    fn ignores_release_and_unknown_button_events() {
        assert!(parse_button_press("short_release", 4).is_none());
        assert!(parse_button_press("long_release", 4).is_none());
        assert!(parse_button_press("initial_press", 5).is_none());
        assert!(parse_button_press("unknown", 4).is_none());
    }
}
