mod buzz_door;
mod control_fan;
mod display_notification;
mod push_notify;
mod set_energy_saving;
mod set_heating;
mod set_light_notification;
mod set_power;

pub use buzz_door::{BuzzDoor, BuzzDoorTarget, Lock};
pub use control_fan::{ControlFan, ControlFanTarget, Fan};
pub use display_notification::{Display, DisplayContent, DisplayNotification};
pub use push_notify::{PushNotification, PushNotify, PushNotifyTarget, PushRecipient, WashingMachineState};
pub use set_energy_saving::{EnergySavingDevice, SetEnergySaving, SetEnergySavingTarget};
pub use set_heating::{HeatingTargetState, SetHeating, SetHeatingTarget};
pub use set_light_notification::{LightSignal, NotificationLight, SetLightNotification, SetLightNotificationTarget};
pub use set_power::{PowerToggle, SetPower, SetPowerTarget};

use derive_more::derive::From;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandState {
    Reflected,
    NotReflected,
    UnobservableDeduplicated,
    UnobservableRepeatable,
}

#[derive(Debug, Clone, PartialEq, From, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    SetPower(SetPower),
    SetHeating(SetHeating),
    DisplayNotification(DisplayNotification),
    PushNotify(PushNotify),
    SetLightNotification(SetLightNotification),
    SetEnergySaving(SetEnergySaving),
    ControlFan(ControlFan),
    BuzzDoor(BuzzDoor),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, From, r#macro::IdDelegation)]
pub enum CommandTarget {
    SetPower(SetPowerTarget),
    SetHeating(SetHeatingTarget),
    Display(Display),
    PushNotify(PushNotifyTarget),
    SetLightNotification(SetLightNotificationTarget),
    SetEnergySaving(SetEnergySavingTarget),
    ControlFan(ControlFanTarget),
    BuzzDoor(BuzzDoorTarget),
}

impl Command {
    pub fn target(&self) -> CommandTarget {
        match self {
            Command::SetPower(command) => CommandTarget::SetPower(command.target()),
            Command::SetHeating(command) => CommandTarget::SetHeating(command.target()),
            Command::DisplayNotification(command) => CommandTarget::Display(command.display),
            Command::PushNotify(command) => CommandTarget::PushNotify(command.target()),
            Command::SetLightNotification(command) => CommandTarget::SetLightNotification(command.target()),
            Command::SetEnergySaving(command) => CommandTarget::SetEnergySaving(command.target()),
            Command::ControlFan(command) => CommandTarget::ControlFan(command.target()),
            Command::BuzzDoor(command) => CommandTarget::BuzzDoor(command.target()),
        }
    }

    pub fn display_parts(&self) -> CommandDisplayParts {
        match self {
            Command::SetPower(command) => command.display_parts(),
            Command::SetHeating(command) => command.display_parts(),
            Command::DisplayNotification(command) => command.display_parts(),
            Command::PushNotify(command) => command.display_parts(),
            Command::SetLightNotification(command) => command.display_parts(),
            Command::SetEnergySaving(command) => command.display_parts(),
            Command::ControlFan(command) => command.display_parts(),
            Command::BuzzDoor(command) => command.display_parts(),
        }
    }
}

impl CommandTarget {
    pub fn to_default_command(&self) -> Option<Command> {
        match self {
            CommandTarget::SetPower(target) => target.to_default_command().map(Into::into),
            CommandTarget::SetHeating(target) => target.to_default_command().map(Into::into),
            CommandTarget::Display(display) => Some(display.to_default_command().into()),
            CommandTarget::PushNotify(target) => target.to_default_command().map(Into::into),
            CommandTarget::SetLightNotification(target) => target.to_default_command().map(Into::into),
            CommandTarget::SetEnergySaving(target) => target.to_default_command().map(Into::into),
            CommandTarget::ControlFan(target) => target.to_default_command().map(Into::into),
            CommandTarget::BuzzDoor(target) => target.to_default_command().map(Into::into),
        }
    }
}

impl From<Command> for CommandTarget {
    fn from(command: Command) -> Self {
        CommandTarget::from(&command)
    }
}

impl From<&Command> for CommandTarget {
    fn from(command: &Command) -> Self {
        command.target()
    }
}

impl std::fmt::Display for CommandTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CommandTarget::SetPower(target) => target.fmt(f),
            CommandTarget::SetHeating(target) => target.fmt(f),
            CommandTarget::Display(display) => display.fmt(f),
            CommandTarget::PushNotify(target) => target.fmt(f),
            CommandTarget::SetLightNotification(target) => target.fmt(f),
            CommandTarget::SetEnergySaving(target) => target.fmt(f),
            CommandTarget::ControlFan(target) => target.fmt(f),
            CommandTarget::BuzzDoor(target) => target.fmt(f),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CommandDisplayParts {
    pub command_type: &'static str,
    pub target: String,
    pub state: String,
}

#[cfg(test)]
mod test {
    use assert_json_diff::assert_json_eq;
    use serde_json::json;

    use super::*;

    #[test]
    fn commands_round_trip_through_json() {
        use crate::core::{
            domain::Radiator,
            range::Range,
            time::DateTime,
            unit::{DegreeCelsius, FanSpeed, Percent},
        };
        let commands = [
            Command::SetPower(SetPower {
                device: PowerToggle::InfraredHeater,
                power_on: true,
            }),
            Command::SetHeating(SetHeating {
                device: Radiator::Kitchen,
                target_state: HeatingTargetState::Heat {
                    target_temperature: Range::new(DegreeCelsius(20.0), DegreeCelsius(21.5)),
                    demand: Percent(42.5),
                },
            }),
            Command::PushNotify(PushNotify::Show {
                recipient: PushRecipient::Dennis,
                notification: PushNotification::WashingMachine(WashingMachineState::InProgress {
                    progress: Percent(70.0),
                    estimated_end: DateTime::from_static_iso("2025-01-01T12:00:00Z"),
                }),
            }),
            Command::PushNotify(PushNotify::Dismiss(PushNotifyTarget::WindowOpened(PushRecipient::Sabine))),
            Command::SetLightNotification(SetLightNotification {
                device: NotificationLight::LivingRoom,
                signal: LightSignal::WindowOpened,
                on: true,
            }),
            Command::SetEnergySaving(SetEnergySaving {
                device: EnergySavingDevice::LivingRoomTv,
                on: false,
            }),
            Command::ControlFan(ControlFan {
                device: Fan::BedroomDehumidifier,
                speed: FanSpeed::Medium,
            }),
            Command::BuzzDoor(BuzzDoor {
                device: Lock::BuildingEntrance,
            }),
        ];
        for command in commands {
            let json = serde_json::to_string(&command).unwrap();
            assert_eq!(serde_json::from_str::<Command>(&json).unwrap(), command);
        }
    }

    #[test]
    fn persisted_fan_and_notification_contracts() {
        let end = crate::core::time::DateTime::from_static_iso("2025-01-01T12:00:00Z");
        for payload in [
            json!({"control_fan": {"device": "bedroom_dehumidifier", "speed": "medium"}}),
            json!({"push_notify": {"operation": "show", "recipient": "dennis", "notification": "window_opened"}}),
            json!({"push_notify": {"operation": "dismiss", "recipient": "dennis", "notification": "window_opened"}}),
            json!({"push_notify": {"operation": "show", "recipient": "dennis", "notification": "washing_machine",
                "state": "in_progress", "progress": 70.0, "estimated_end": end}}),
            json!({"push_notify": {"operation": "show", "recipient": "dennis", "notification": "washing_machine", "state": "done"}}),
            json!({"push_notify": {"operation": "dismiss", "recipient": "dennis", "notification": "washing_machine"}}),
        ] {
            let command: Command = serde_json::from_value(payload.clone()).unwrap();
            assert_json_eq!(command, payload);
        }
    }

    #[test]
    fn light_notification_serializes_its_signal_and_state() {
        assert_json_eq!(
            Command::SetLightNotification(SetLightNotification {
                device: NotificationLight::LivingRoom,
                signal: LightSignal::WindowOpened,
                on: true,
            }),
            json!({
                "set_light_notification": {
                    "device": "living_room",
                    "signal": "window_opened",
                    "on": true
                }
            })
        );
    }

    #[test]
    fn one_shot_targets_have_no_default_command() {
        let target = CommandTarget::BuzzDoor(BuzzDoorTarget {
            device: Lock::BuildingEntrance,
        });

        assert!(target.to_default_command().is_none());
    }

    #[test]
    fn notification_targets_have_clear_ids_and_display() {
        let display = CommandTarget::Display(Display::Vacation);
        assert_eq!(display.to_string(), "Display[Vacation]");
        assert_eq!(
            display.to_default_command().unwrap().display_parts().target,
            "Display[Vacation]"
        );

        let push_command = Command::PushNotify(PushNotify::Show {
            recipient: PushRecipient::Dennis,
            notification: PushNotification::WindowOpened,
        });
        let push_target = CommandTarget::from(&push_command);

        assert_eq!(push_target.ext_id().to_string(), "push_notify_target::window_opened::dennis");
        assert_eq!(push_target.to_string(), "WindowOpened @ Dennis");
        assert_eq!(push_command.display_parts().target, "WindowOpened @ Dennis");
        assert_eq!(push_command.display_parts().state, "Show");

        let light_command = Command::SetLightNotification(SetLightNotification {
            device: NotificationLight::LivingRoom,
            signal: LightSignal::WindowOpened,
            on: true,
        });
        let light_target = CommandTarget::from(&light_command);

        assert_eq!(light_target.ext_id().to_string(), "set_light_notification_target::living_room");
        assert_eq!(light_target.to_string(), "SetLightNotification[LivingRoom]");
    }
}
