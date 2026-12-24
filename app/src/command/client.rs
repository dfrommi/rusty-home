use infrastructure::TraceContext;
use r#macro::Id;
use std::sync::Arc;
use tracing::Instrument;

use crate::{
    command::{
        Command, CommandDisplayParts, CommandState, CommandTarget,
        adapter::{CommandExecution, CommandExecutionRepository},
    },
    core::id::ExternalId,
    home_state::StateSnapshot,
    observability::system_metric_increment,
    t,
    trigger::UserTriggerId,
};

use super::CommandDispatcher;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Id)]
pub enum CommandExecutionResult {
    Debounced,
    AlreadyReflected,
    AlreadyExecuted,
    Executed,
}

#[derive(Clone)]
pub struct CommandClient {
    dispatcher: Arc<CommandDispatcher>,
    execution_repository: Arc<CommandExecutionRepository>,
}

impl CommandClient {
    pub(super) fn new(dispatcher: CommandDispatcher, execution_repository: CommandExecutionRepository) -> Self {
        Self {
            dispatcher: Arc::new(dispatcher),
            execution_repository: Arc::new(execution_repository),
        }
    }

    pub async fn execute(
        &self,
        command: Command,
        source: ExternalId,
        user_trigger_id: Option<UserTriggerId>, //TODO correlation_id instead of DB id
        snapshot: &StateSnapshot,
    ) -> anyhow::Result<CommandExecutionResult> {
        let display_parts = command.display_parts();
        let user_generated = user_trigger_id.is_some();
        let span = tracing::info_span!(
            "execute_command",
            source = %source,
            user_generated,
            command_type = display_parts.command_type,
            target = display_parts.target,
            command_target = display_parts.target,
            state = display_parts.state,
        );
        async {
            let target = CommandTarget::from(&command);
            let outcome = self
                .try_execute(&command, &target, snapshot, &source, user_trigger_id.as_ref())
                .await;
            let trace = TraceContext::current();
            trace.record_json("command", &serde_json::json!(command));
            record_outcome(&trace, &target, &outcome);
            log_execution(&display_parts, &source, user_generated, &outcome);
            outcome
        }
        .instrument(span)
        .await
    }

    async fn try_execute(
        &self,
        command: &Command,
        target: &CommandTarget,
        snapshot: &StateSnapshot,
        source: &ExternalId,
        trigger: Option<&UserTriggerId>,
    ) -> anyhow::Result<CommandExecutionResult> {
        let latest_execution = self.execution_repository.latest_for(target).await;
        let command_state = self.dispatcher.command_state(command, snapshot).await?;
        if let Some(result) = skip_reason(command, command_state, latest_execution.as_ref()) {
            return Ok(result);
        }
        let result = self.dispatcher.dispatch(command).await?;
        if result == CommandExecutionResult::Executed
            && let Err(error) = self
                .execution_repository
                .record_execution(command, source, trigger)
                .await
        {
            tracing::error!(%target, %error, "Command dispatched but execution could not be saved");
        }
        Ok(result)
    }
}

fn skip_reason(
    command: &Command,
    command_state: CommandState,
    latest_execution: Option<&CommandExecution>,
) -> Option<CommandExecutionResult> {
    let same_command = latest_execution.is_some_and(|execution| execution.command == *command);
    let recent_same_command = latest_execution
        .is_some_and(|execution| execution.command == *command && execution.created.elapsed() < t!(30 seconds));

    match command_state {
        CommandState::Reflected => Some(CommandExecutionResult::AlreadyReflected),
        CommandState::NotReflected if recent_same_command => Some(CommandExecutionResult::Debounced),
        CommandState::NotReflected => None,
        CommandState::UnobservableDeduplicated if same_command => Some(CommandExecutionResult::AlreadyExecuted),
        CommandState::UnobservableDeduplicated => None,
        CommandState::UnobservableRepeatable if recent_same_command => Some(CommandExecutionResult::Debounced),
        CommandState::UnobservableRepeatable => None,
    }
}

fn record_outcome(trace: &TraceContext, target: &CommandTarget, outcome: &anyhow::Result<CommandExecutionResult>) {
    let result = match outcome {
        Ok(result) => result.ext_id().variant_name().to_owned(),
        Err(_) => "error".to_owned(),
    };

    trace.record("outcome", result.as_str());

    match outcome {
        Ok(_) => trace.set_ok(),
        Err(error) => trace.set_error(error.to_string()),
    }

    let metric_target = target.to_string();
    system_metric_increment(
        "command_execution",
        &[("target", metric_target.as_str()), ("result", result.as_str())],
    );
}

fn log_execution(
    display_parts: &CommandDisplayParts,
    source: &ExternalId,
    user_generated: bool,
    outcome: &anyhow::Result<CommandExecutionResult>,
) {
    match outcome {
        Ok(CommandExecutionResult::Executed) => tracing::info!(
            event = "command_executed",
            command_type = display_parts.command_type,
            command_target = display_parts.target,
            state = display_parts.state,
            user_generated = user_generated,
            source = source.to_string(),
            "Command executed"
        ),
        Err(e) => tracing::error!(
            event = "command_error",
            command_type = display_parts.command_type,
            command_target = display_parts.target,
            state = display_parts.state,
            user_generated = user_generated,
            source = source.to_string(),
            "Command execution failed: {}",
            e
        ),
        Ok(
            CommandExecutionResult::Debounced
            | CommandExecutionResult::AlreadyReflected
            | CommandExecutionResult::AlreadyExecuted,
        ) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::{
        BuzzDoor, Lock, PowerToggle, PushNotification, PushNotify, PushNotifyTarget, PushRecipient, SetPower,
    };

    fn execution(command: Command, elapsed: crate::core::time::Duration) -> CommandExecution {
        CommandExecution {
            command,
            created: crate::core::time::DateTime::now() - elapsed,
        }
    }

    fn phone_notification(show: bool) -> Command {
        if show {
            PushNotify::Show {
                recipient: PushRecipient::Dennis,
                notification: PushNotification::WindowOpened,
            }
            .into()
        } else {
            PushNotify::Dismiss(PushNotifyTarget::WindowOpened(PushRecipient::Dennis)).into()
        }
    }

    #[test]
    fn reflected_state_takes_priority_over_recent_execution() {
        let command = Command::SetPower(SetPower {
            device: PowerToggle::Dehumidifier,
            power_on: true,
        });
        let recent = execution(command.clone(), crate::t!(1 seconds));

        assert_eq!(
            skip_reason(&command, CommandState::Reflected, Some(&recent)),
            Some(CommandExecutionResult::AlreadyReflected)
        );
    }

    #[test]
    fn unreflected_state_retries_after_the_debounce_window() {
        let command = Command::SetPower(SetPower {
            device: PowerToggle::Dehumidifier,
            power_on: true,
        });
        let recent = execution(command.clone(), crate::t!(1 seconds));
        let stale = execution(command.clone(), crate::t!(1 minutes));

        assert_eq!(
            skip_reason(&command, CommandState::NotReflected, Some(&recent)),
            Some(CommandExecutionResult::Debounced)
        );
        assert_eq!(skip_reason(&command, CommandState::NotReflected, Some(&stale)), None);
    }

    #[test]
    fn repeatable_unobservable_commands_use_the_cooldown_window() {
        let command: Command = BuzzDoor {
            device: Lock::BuildingEntrance,
        }
        .into();
        let recent = execution(command.clone(), crate::t!(1 seconds));
        let stale = execution(command.clone(), crate::t!(1 minutes));

        assert_eq!(
            skip_reason(&command, CommandState::UnobservableRepeatable, Some(&recent)),
            Some(CommandExecutionResult::Debounced)
        );
        assert_eq!(skip_reason(&command, CommandState::UnobservableRepeatable, Some(&stale)), None);
    }

    #[test]
    fn unobservable_notification_deduplicates_by_successful_command_equality() {
        let command = phone_notification(true);
        let previous = execution(command.clone(), crate::t!(1 minutes));
        let dismiss = execution(phone_notification(false), crate::t!(1 minutes));

        assert_eq!(
            skip_reason(&command, CommandState::UnobservableDeduplicated, Some(&previous)),
            Some(CommandExecutionResult::AlreadyExecuted)
        );
        assert_eq!(
            skip_reason(&command, CommandState::UnobservableDeduplicated, Some(&dismiss),),
            None
        );
    }
}
