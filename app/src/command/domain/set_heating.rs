use crate::{
    command::CommandDisplayParts,
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius, Percent},
    },
};
use r#macro::Id;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

impl SetHeating {
    pub(super) fn target(&self) -> SetHeatingTarget {
        SetHeatingTarget { device: self.device }
    }

    pub(super) fn display_parts(&self) -> CommandDisplayParts {
        CommandDisplayParts {
            command_type: "SetHeating",
            target: self.device.to_string(),
            state: self.target_state.to_string(),
        }
    }
}

impl SetHeatingTarget {
    pub(super) fn to_default_command(self) -> Option<SetHeating> {
        Some(self.to_command(HeatingTargetState::Off))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
