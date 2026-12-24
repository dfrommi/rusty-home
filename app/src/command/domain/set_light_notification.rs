use crate::{
    command::{CommandDisplayParts, CommandState},
    home_state::{PowerAvailable, StateSnapshot},
};
use anyhow::Result;
use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, derive_more::Display, Id, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum NotificationLight {
    LivingRoom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, derive_more::Display, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum LightSignal {
    WindowOpened,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetLightNotification {
    pub device: NotificationLight,
    pub signal: LightSignal,
    pub on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display, Id)]
#[display("SetLightNotification[{}]", device)]
pub struct SetLightNotificationTarget {
    pub device: NotificationLight,
}

impl SetLightNotificationTarget {
    pub fn to_command(self, signal: LightSignal, on: bool) -> SetLightNotification {
        SetLightNotification {
            device: self.device,
            signal,
            on,
        }
    }
}

impl SetLightNotification {
    pub(super) fn target(&self) -> SetLightNotificationTarget {
        SetLightNotificationTarget { device: self.device }
    }

    pub(super) fn display_parts(&self) -> CommandDisplayParts {
        CommandDisplayParts {
            command_type: "SetLightNotification",
            target: self.device.to_string(),
            state: if self.on { "on" } else { "off" }.to_owned(),
        }
    }

    pub fn command_state(&self, snapshot: &StateSnapshot) -> Result<CommandState> {
        let state_item = match self.device {
            NotificationLight::LivingRoom => PowerAvailable::LivingRoomNotificationLight,
        };
        let powered = snapshot.try_get(state_item)?.value;
        Ok(if powered == self.on {
            CommandState::Reflected
        } else {
            CommandState::NotReflected
        })
    }
}

impl SetLightNotificationTarget {
    pub(super) fn to_default_command(self) -> Option<SetLightNotification> {
        Some(self.to_command(LightSignal::WindowOpened, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_creates_a_cleared_command_by_default() {
        let target = SetLightNotificationTarget {
            device: NotificationLight::LivingRoom,
        };

        let command = target
            .to_default_command()
            .expect("notification light target has a default command");

        assert_eq!(command.signal, LightSignal::WindowOpened);
        assert!(!command.on);
    }

    #[test]
    fn light_notification_requires_matching_power_feedback() -> anyhow::Result<()> {
        use crate::{
            core::timeseries::{DataFrame, DataPoint},
            home_state::{HomeStateValue, StateCalculationResult},
            t,
        };

        let target = SetLightNotificationTarget {
            device: NotificationLight::LivingRoom,
        };
        let on = target.to_command(LightSignal::WindowOpened, true);
        assert!(on.command_state(&StateSnapshot::default()).is_err());

        let now = t!(now);
        let id = PowerAvailable::LivingRoomNotificationLight;
        let frame = DataFrame::new([DataPoint::new(HomeStateValue::PowerAvailable(id, true), now)]);
        let snapshot = StateSnapshot::new(StateCalculationResult::new(now, [(id.into(), frame)].into()));
        assert_eq!(on.command_state(&snapshot)?, CommandState::Reflected);
        let off = target.to_command(LightSignal::WindowOpened, false);
        assert_eq!(off.command_state(&snapshot)?, CommandState::NotReflected);
        Ok(())
    }
}
