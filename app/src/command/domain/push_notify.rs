use crate::t;
use crate::{
    command::{CommandDisplayParts, CommandState},
    core::{time::DateTime, unit::Percent},
    home_state::StateSnapshot,
};
use anyhow::Result;
use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum PushNotify {
    Dismiss(PushNotifyTarget),
    Show {
        recipient: PushRecipient,
        #[serde(flatten)]
        notification: PushNotification,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, derive_more::Display)]
#[serde(tag = "notification", rename_all = "snake_case")]
pub enum PushNotification {
    WindowOpened,
    WashingMachine(WashingMachineState),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, derive_more::Display)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum WashingMachineState {
    Done,
    #[display("InProgess({})", estimated_end)]
    InProgress {
        progress: Percent,
        estimated_end: DateTime,
    },
}

impl WashingMachineState {
    pub fn in_progress(started_at: DateTime, estimated_end: DateTime) -> Self {
        let now = DateTime::now();
        let safe_end = estimated_end.max(now + t!(2 minutes)).max(started_at + t!(100 seconds));
        let duration_ms = (safe_end.unix_millis() - started_at.unix_millis()).max(1);
        let elapsed_ms = (now.unix_millis() - started_at.unix_millis()).clamp(0, duration_ms);
        let progress = Percent((elapsed_ms as f64 / duration_ms as f64 * 100.0).trunc()).clamp();

        Self::InProgress {
            progress,
            estimated_end: safe_end,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Id, Serialize, Deserialize, derive_more::Display)]
#[serde(tag = "notification", content = "recipient", rename_all = "snake_case")]
pub enum PushNotifyTarget {
    #[display("WindowOpened @ {}", _0)]
    WindowOpened(PushRecipient),
    #[display("WashingMachine @ {}", _0)]
    WashingMachine(PushRecipient),
}

impl PushNotifyTarget {
    pub fn recipient(&self) -> PushRecipient {
        match self {
            PushNotifyTarget::WindowOpened(recipient) => *recipient,
            PushNotifyTarget::WashingMachine(recipient) => *recipient,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, derive_more::Display, Id, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum PushRecipient {
    Dennis,
    Sabine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, derive_more::Display)]
#[serde(rename_all = "snake_case")]
pub enum PushNotifyOperation {
    Show,
    Dismiss,
}

impl PushNotify {
    pub(super) fn target(&self) -> PushNotifyTarget {
        match self {
            PushNotify::Dismiss(target) => *target,
            PushNotify::Show {
                recipient,
                notification: PushNotification::WindowOpened,
            } => PushNotifyTarget::WindowOpened(*recipient),
            PushNotify::Show {
                recipient,
                notification: PushNotification::WashingMachine(_),
            } => PushNotifyTarget::WashingMachine(*recipient),
        }
    }

    pub(super) fn display_parts(&self) -> CommandDisplayParts {
        let target = self.target();
        let operation = match self {
            PushNotify::Dismiss(_) => PushNotifyOperation::Dismiss,
            PushNotify::Show { .. } => PushNotifyOperation::Show,
        };

        CommandDisplayParts {
            command_type: "PushNotify",
            target: target.to_string(),
            state: operation.to_string(),
        }
    }

    pub(super) fn command_state(&self, _snapshot: &StateSnapshot) -> Result<CommandState> {
        Ok(CommandState::UnobservableDeduplicated)
    }
}

impl PushNotifyTarget {
    pub(super) fn to_default_command(self) -> Option<PushNotify> {
        Some(PushNotify::Dismiss(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_command_targets_the_notification_for_its_recipient() {
        let command = PushNotify::Show {
            recipient: PushRecipient::Dennis,
            notification: PushNotification::WindowOpened,
        };

        assert_eq!(command.target(), PushNotifyTarget::WindowOpened(PushRecipient::Dennis));
        assert_eq!(command.display_parts().state, "Show");
    }

    #[test]
    fn target_creates_a_dismiss_command_by_default() {
        let target = PushNotifyTarget::WindowOpened(PushRecipient::Sabine);

        let command = target
            .to_default_command()
            .expect("push notification target has a default command");

        assert_eq!(command, PushNotify::Dismiss(target));
    }

    #[tokio::test]
    async fn washing_machine_progress_changes_command_equality() {
        let now = DateTime::from_static_iso("2025-01-01T12:00:00Z");
        let started_at = now - t!(10 minutes);
        let estimated_end = now + t!(10 minutes);
        let initial_state = now
            .eval_timeshifted(async { WashingMachineState::in_progress(started_at, estimated_end) })
            .await;
        let later = now + t!(1 minutes);
        let later_state = later
            .eval_timeshifted(async { WashingMachineState::in_progress(started_at, estimated_end) })
            .await;

        assert_ne!(initial_state, later_state);
    }

    #[test]
    fn push_notification_is_unobservable_and_deduplicated() {
        let command = PushNotify::Show {
            recipient: PushRecipient::Dennis,
            notification: PushNotification::WindowOpened,
        };

        assert_eq!(command.display_parts().command_type, "PushNotify");
        assert_eq!(command.display_parts().target, "WindowOpened @ Dennis");
        assert_eq!(command.display_parts().state, "Show");
        assert!(matches!(
            command.command_state(&StateSnapshot::default()),
            Ok(CommandState::UnobservableDeduplicated)
        ));
    }
}
