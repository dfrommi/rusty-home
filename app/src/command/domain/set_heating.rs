use crate::{
    command::{CommandBehavior, CommandDisplayParts, CommandState, CommandTargetBehavior},
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius, Percent},
    },
    home_state::StateSnapshot,
};
use anyhow::Result;
use r#macro::Id;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum HeatingTargetState {
    Off,
    Heat {
        target_temperature: Range<DegreeCelsius>,
        demand: Percent,
    },
}

impl std::fmt::Display for HeatingTargetState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeatingTargetState::Off => write!(f, "Off"),
            HeatingTargetState::Heat {
                target_temperature,
                demand,
            } => write!(f, "Heat {} ({})", target_temperature, demand),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetHeating {
    pub device: Radiator,
    pub target_state: HeatingTargetState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, derive_more::Display, Id)]
#[display("SetHeating[{}]", device)]
pub struct SetHeatingTarget {
    pub device: Radiator,
}

impl SetHeatingTarget {
    pub fn to_command(self, target_state: HeatingTargetState) -> SetHeating {
        SetHeating {
            device: self.device,
            target_state,
        }
    }
}

impl From<SetHeating> for SetHeatingTarget {
    fn from(command: SetHeating) -> Self {
        Self::from(&command)
    }
}

impl From<&SetHeating> for SetHeatingTarget {
    fn from(command: &SetHeating) -> Self {
        Self { device: command.device }
    }
}

impl CommandBehavior for SetHeating {
    type Target = SetHeatingTarget;

    fn target(&self) -> Self::Target {
        self.into()
    }

    fn display_parts(&self) -> CommandDisplayParts {
        CommandDisplayParts {
            command_type: "SetHeating",
            target: self.device.to_string(),
            state: self.target_state.to_string(),
        }
    }

    fn command_state(&self, _snapshot: &StateSnapshot) -> Result<CommandState> {
        // Idle does not confirm Off. Only the dispatcher can check the latest TRV configuration.
        anyhow::bail!("SetHeating reflection requires the thermostat ACL")
    }
}

impl CommandTargetBehavior for SetHeatingTarget {
    type Command = SetHeating;

    fn to_default_command(&self) -> Option<Self::Command> {
        Some(self.to_command(HeatingTargetState::Off))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_home_snapshot_cannot_confirm_thermostat_off() {
        let command = SetHeating {
            device: Radiator::Kitchen,
            target_state: HeatingTargetState::Off,
        };
        assert!(command.command_state(&StateSnapshot::default()).is_err());
    }

    #[test]
    fn target_creates_a_command_with_the_requested_state() {
        let target = SetHeatingTarget {
            device: Radiator::Bedroom,
        };

        let command = target.to_command(HeatingTargetState::Off);

        assert_eq!(command.device, Radiator::Bedroom);
        assert!(matches!(command.target_state, HeatingTargetState::Off));
    }

    #[test]
    fn target_creates_an_off_command_by_default() {
        let target = SetHeatingTarget {
            device: Radiator::Bathroom,
        };

        let command = target
            .to_default_command()
            .expect("heating target has a default command");

        assert_eq!(command.device, Radiator::Bathroom);
        assert!(matches!(command.target_state, HeatingTargetState::Off));
    }

    #[test]
    fn command_exposes_its_target_and_display_parts() {
        let command = SetHeating {
            device: Radiator::Kitchen,
            target_state: HeatingTargetState::Off,
        };

        assert_eq!(
            command.target(),
            SetHeatingTarget {
                device: Radiator::Kitchen
            }
        );
        assert_eq!(command.display_parts().command_type, "SetHeating");
        assert_eq!(command.display_parts().target, "Kitchen");
        assert_eq!(command.display_parts().state, "Off");
    }
}
