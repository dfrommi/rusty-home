mod config;

use crate::client::z2m;
use crate::{
    core::DeviceConfig,
    trigger::{DualButtonPress, RemoteTrigger, RemoteTriggerTarget},
};

pub struct Z2mRemoteIncomingDataSource {
    device_config: DeviceConfig<RemoteTriggerTarget>,
    actions: z2m::Actions,
}

impl Z2mRemoteIncomingDataSource {
    pub async fn new(client: &z2m::Z2mClient) -> anyhow::Result<Self> {
        let device_config = DeviceConfig::new(&config::default_z2m_remote_config());
        let actions = client.subscribe_actions().await?.for_devices(device_config.keys());
        Ok(Self { device_config, actions })
    }

    pub async fn recv_multi(&mut self) -> Option<Vec<RemoteTrigger>> {
        loop {
            let event = self.actions.recv().await?;
            let Some(targets) = self.device_config.get_optional(&event.device_id) else {
                continue;
            };
            let Some(button_press) = parse_button_press(&event.action) else {
                continue;
            };
            return Some(
                targets
                    .iter()
                    .filter_map(|target| match target {
                        RemoteTriggerTarget::BedroomDoorRemote => {
                            Some(RemoteTrigger::BedroomDoorRemote(button_press.clone()))
                        }
                        RemoteTriggerTarget::BedframeRemote => None,
                    })
                    .collect(),
            );
        }
    }
}

fn parse_button_press(action: &str) -> Option<DualButtonPress> {
    match action {
        "on" => Some(DualButtonPress::SingleOn),
        "brightness_move_up" => Some(DualButtonPress::HoldOn),
        "off" => Some(DualButtonPress::SingleOff),
        "brightness_move_down" => Some(DualButtonPress::HoldOff),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_known_action() {
        assert!(matches!(parse_button_press("off"), Some(DualButtonPress::SingleOff)));
        assert!(matches!(
            parse_button_press("brightness_move_up"),
            Some(DualButtonPress::HoldOn)
        ));
    }

    #[test]
    fn ignore_unknown_action() {
        assert!(parse_button_press("toggle").is_none());
    }
}
