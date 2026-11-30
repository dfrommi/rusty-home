use crate::{
    command::{CommandBehavior, CommandDisplayParts, CommandState, CommandTargetBehavior},
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius, Percent},
    },
    home_state::{HeatingDemandLimit, HeatingEnabled, SetPoint, StateSnapshot},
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
        /// Request a heating start, even if heating is already enabled but idle.
        start_heating: bool,
    },
}

impl std::fmt::Display for HeatingTargetState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HeatingTargetState::Off => write!(f, "Off"),
            HeatingTargetState::Heat {
                target_temperature,
                demand,
                start_heating,
            } => {
                write!(f, "Heat {} ({})", target_temperature, demand)?;
                if *start_heating {
                    write!(f, " [start heating]")?;
                }
                Ok(())
            }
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

    fn command_state(&self, snapshot: &StateSnapshot) -> Result<CommandState> {
        let (target_temperature, demand, heating_enabled, start_heating) = match &self.target_state {
            HeatingTargetState::Off => (Range::new(DegreeCelsius(0.0), DegreeCelsius(0.0)), Percent(0.0), false, false),
            HeatingTargetState::Heat {
                target_temperature,
                demand,
                start_heating,
            } => (target_temperature.clone(), *demand, true, *start_heating),
        };

        let current_setpoint_range = snapshot.try_get(SetPoint::Current(self.device))?.value;
        let current_demand = snapshot.try_get(HeatingDemandLimit::Current(self.device))?.value;
        let current_heating_enabled = snapshot.try_get(HeatingEnabled::Radiator(self.device))?.value;
        let is_reflected = current_setpoint_range == target_temperature
            && current_demand == demand
            && current_heating_enabled == heating_enabled
            && (!start_heating || snapshot.try_get(self.device.current_heating_demand())?.value > Percent(0.0));

        tracing::debug!(
            "Checking if SetHeating command for device {:?} is reflected in state: current setpoint range: {:?}, target setpoint range: {:?}, current on-position: {:?}, target on-position: {:?}, current heating enabled: {}, target heating enabled: {}, start heating requested: {}, is_reflected: {}",
            self.device,
            current_setpoint_range,
            target_temperature,
            current_demand,
            demand,
            current_heating_enabled,
            heating_enabled,
            start_heating,
            is_reflected
        );

        Ok(if is_reflected {
            CommandState::Reflected
        } else {
            CommandState::NotReflected
        })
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

    use crate::{
        core::{
            timeseries::{DataFrame, DataPoint},
            unit::Percent,
        },
        home_state::{HomeStateId, HomeStateValue, StateCalculationResult},
        t,
    };

    fn heat(start_heating: bool) -> SetHeating {
        SetHeating {
            device: Radiator::Kitchen,
            target_state: HeatingTargetState::Heat {
                target_temperature: Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
                demand: Percent(12.0),
                start_heating,
            },
        }
    }

    fn matching_configuration(
        command: &SetHeating,
        enabled: Option<bool>,
        active_demand: Option<f64>,
    ) -> StateSnapshot {
        let (setpoints, demand) = match &command.target_state {
            HeatingTargetState::Off => (Range::new(DegreeCelsius(0.0), DegreeCelsius(0.0)), Percent(0.0)),
            HeatingTargetState::Heat {
                target_temperature,
                demand,
                ..
            } => (target_temperature.clone(), *demand),
        };
        let mut values = vec![
            HomeStateValue::SetPoint(SetPoint::Current(command.device), setpoints),
            HomeStateValue::HeatingDemandLimit(HeatingDemandLimit::Current(command.device), demand),
        ];
        if let Some(enabled) = enabled {
            values.push(HomeStateValue::HeatingEnabled(
                HeatingEnabled::Radiator(command.device),
                enabled,
            ));
        }
        if let Some(demand) = active_demand {
            values.push(HomeStateValue::HeatingDemand(
                command.device.current_heating_demand(),
                Percent(demand),
            ));
        }
        let data = values
            .into_iter()
            .map(|value| (HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, t!(now))])))
            .collect();
        StateSnapshot::new(StateCalculationResult::new(t!(now), data))
    }

    #[test]
    fn matching_heat_configuration_still_repairs_disabled_heating() -> anyhow::Result<()> {
        let command = heat(false);
        let snapshot = matching_configuration(&command, Some(false), None);
        assert_eq!(command.command_state(&snapshot)?, CommandState::NotReflected);
        Ok(())
    }

    #[test]
    fn enabled_heating_does_not_need_to_be_active_for_normal_configuration_to_be_reflected() -> anyhow::Result<()> {
        let command = heat(false);
        let snapshot = matching_configuration(&command, Some(true), Some(0.0));
        assert_eq!(command.command_state(&snapshot)?, CommandState::Reflected);
        Ok(())
    }

    #[test]
    fn explicit_start_is_only_reflected_once_heating_is_active() -> anyhow::Result<()> {
        let command = heat(true);
        for (active_demand, expected) in [(0.0, CommandState::NotReflected), (12.0, CommandState::Reflected)] {
            let snapshot = matching_configuration(&command, Some(true), Some(active_demand));
            assert_eq!(command.command_state(&snapshot)?, expected);
        }
        Ok(())
    }

    #[test]
    fn missing_enabled_feedback_is_not_assumed_to_match() {
        let command = heat(false);
        let snapshot = matching_configuration(&command, None, None);
        assert!(command.command_state(&snapshot).is_err());
    }

    #[test]
    fn off_requires_heating_to_be_disabled_even_when_other_settings_match() -> anyhow::Result<()> {
        let command = SetHeating {
            device: Radiator::Kitchen,
            target_state: HeatingTargetState::Off,
        };
        for (enabled, expected) in [(true, CommandState::NotReflected), (false, CommandState::Reflected)] {
            let snapshot = matching_configuration(&command, Some(enabled), None);
            assert_eq!(command.command_state(&snapshot)?, expected);
        }
        Ok(())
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
