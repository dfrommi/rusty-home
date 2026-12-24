use crate::{
    command::{CommandDisplayParts, CommandState},
    home_state::{EnergySaving, StateSnapshot},
};
use anyhow::Result;
use derive_more::derive::Display;
use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Display, Id, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum EnergySavingDevice {
    LivingRoomTv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetEnergySaving {
    pub device: EnergySavingDevice,
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, derive_more::Display, Id)]
#[display("SetEnergySaving[{}]", device)]
pub struct SetEnergySavingTarget {
    pub device: EnergySavingDevice,
}

impl SetEnergySavingTarget {
    pub fn to_command(&self, on: bool) -> SetEnergySaving {
        SetEnergySaving {
            device: self.device.clone(),
            on,
        }
    }
}

impl SetEnergySaving {
    pub(super) fn target(&self) -> SetEnergySavingTarget {
        SetEnergySavingTarget {
            device: self.device.clone(),
        }
    }

    pub(super) fn display_parts(&self) -> CommandDisplayParts {
        CommandDisplayParts {
            command_type: "SetEnergySaving",
            target: self.device.to_string(),
            state: if self.on { "on" } else { "off" }.to_owned(),
        }
    }

    pub(super) fn command_state(&self, snapshot: &StateSnapshot) -> Result<CommandState> {
        let state_device = match self.device {
            EnergySavingDevice::LivingRoomTv => EnergySaving::LivingRoomTv,
        };
        Ok(if snapshot.try_get(state_device)?.value == self.on {
            CommandState::Reflected
        } else {
            CommandState::NotReflected
        })
    }
}

impl SetEnergySavingTarget {
    pub(super) fn to_default_command(&self) -> Option<SetEnergySaving> {
        Some(self.to_command(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_creates_a_command_with_the_requested_state() {
        let target = SetEnergySavingTarget {
            device: EnergySavingDevice::LivingRoomTv,
        };

        let command = target.to_command(false);

        assert_eq!(command.device, EnergySavingDevice::LivingRoomTv);
        assert!(!command.on);
    }

    #[test]
    fn target_enables_energy_saving_by_default() {
        let target = SetEnergySavingTarget {
            device: EnergySavingDevice::LivingRoomTv,
        };

        let command = target
            .to_default_command()
            .expect("energy-saving target has a default command");

        assert!(command.on);
    }

    #[test]
    fn command_exposes_its_target_and_display_parts() {
        let command = SetEnergySaving {
            device: EnergySavingDevice::LivingRoomTv,
            on: true,
        };

        assert_eq!(
            command.target(),
            SetEnergySavingTarget {
                device: EnergySavingDevice::LivingRoomTv
            }
        );
        assert_eq!(command.display_parts().command_type, "SetEnergySaving");
        assert_eq!(command.display_parts().target, "LivingRoomTv");
        assert_eq!(command.display_parts().state, "on");
    }
}
