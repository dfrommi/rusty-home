use super::{CommandDisplayParts, CommandState};
use crate::core::time::Duration;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, r#macro::Id, derive_more::Display, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[display("Display[{_variant}]")]
pub enum Display {
    Vacation,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, derive_more::Display)]
#[serde(tag = "notification", rename_all = "snake_case")]
pub enum DisplayContent {
    #[display("VacationCountdown({days})")]
    VacationCountdown {
        days: u32,
    },
    Blank,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayNotification {
    pub display: Display,
    #[serde(flatten)]
    pub content: DisplayContent,
    pub checkin_interval: Option<Duration>,
}

impl DisplayNotification {
    pub fn command_state(&self) -> CommandState {
        CommandState::UnobservableDeduplicated
    }

    pub(super) fn display_parts(&self) -> CommandDisplayParts {
        CommandDisplayParts {
            command_type: "DisplayNotification",
            target: self.display.to_string(),
            state: self.content.to_string(),
        }
    }
}

impl Display {
    pub(super) fn to_default_command(self) -> DisplayNotification {
        DisplayNotification {
            display: self,
            content: DisplayContent::Blank,
            checkin_interval: None,
        }
    }
}
