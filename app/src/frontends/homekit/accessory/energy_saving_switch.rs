use super::{Accessory, HomekitCommand};
use crate::{
    frontends::homekit::{HomekitCharacteristic, HomekitEvent, HomekitService, HomekitTarget, HomekitTargetConfig},
    home_state::{EnergySaving, HomeStateValue},
    trigger::{OnOffDevice, UserTrigger},
};

pub struct EnergySavingSwitch {
    name: &'static str,
    target: EnergySaving,
}

impl EnergySavingSwitch {
    pub fn new(name: &'static str, target: EnergySaving) -> Self {
        Self { name, target }
    }
}

impl Accessory for EnergySavingSwitch {
    fn get_all_targets(&self) -> Vec<HomekitTargetConfig> {
        vec![self.target_config()]
    }

    fn export_state(&mut self, state: &HomeStateValue) -> Vec<HomekitEvent> {
        match state {
            HomeStateValue::EnergySaving(id, enabled) if *id == self.target => vec![HomekitEvent {
                target: self.homekit_target(),
                value: serde_json::json!(!enabled),
            }],
            _ => Vec::new(),
        }
    }

    fn process_triggers(&mut self, trigger: &HomekitEvent) -> Vec<HomekitCommand> {
        if trigger.target == self.homekit_target() {
            if let Some(is_on) = trigger.value.as_bool() {
                let energy_saving = !is_on;
                return vec![HomekitCommand::immediate(UserTrigger::DevicePower {
                    device: OnOffDevice::LivingRoomTvEnergySaving,
                    on: energy_saving,
                })];
            }

            tracing::warn!("EnergySavingSwitch {} received invalid payload: {}", self.name, trigger.value);
        }

        Vec::new()
    }
}

impl EnergySavingSwitch {
    fn homekit_target(&self) -> HomekitTarget {
        HomekitTarget::new(self.name.to_string(), HomekitService::Switch, HomekitCharacteristic::On)
    }

    fn target_config(&self) -> HomekitTargetConfig {
        self.homekit_target().into_config()
    }
}
