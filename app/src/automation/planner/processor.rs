use anyhow::Result;
use infrastructure::TraceContext;
use std::collections::HashMap;

use crate::automation::{HomeAction, RuleEvaluationContext, RuleResult};
use crate::command::{Command, CommandClient, CommandExecutionResult, CommandTarget};
use crate::core::{id::ExternalId, time::DateTime};
use crate::home_state::StateSnapshot;
use crate::trigger::{TriggerClient, UserTriggerId};

pub type ActivationHistory = HashMap<CommandTarget, HashMap<ExternalId, DateTime>>;

#[derive(Debug)]
enum PlanResult {
    Active(Option<UserTriggerId>),
    Executed(Option<UserTriggerId>),
    Skipped,
}

impl PlanResult {
    fn trigger_id(&self) -> Option<&UserTriggerId> {
        match self {
            Self::Active(trigger_id) | Self::Executed(trigger_id) => trigger_id.as_ref(),
            Self::Skipped => None,
        }
    }
}

#[tracing::instrument(name = "plan_for_home", skip_all)]
pub async fn plan_for_home(
    snapshot: &StateSnapshot,
    command_client: &CommandClient,
    trigger_client: &TriggerClient,
    activations: &mut ActivationHistory,
) -> anyhow::Result<()> {
    if let Some(correlation_id) = snapshot.correlation_id() {
        TraceContext::current().link_to(correlation_id);
    }

    tracing::info!("Start planning");
    let planner = Planner::new(snapshot, command_client, trigger_client)?;
    let result = planner.run(activations).await;

    if let Err(error) = &result {
        TraceContext::current().set_error(error.to_string());
    }
    result?;

    tracing::info!("Planning done");
    Ok(())
}

struct Planner<'a> {
    command_client: &'a CommandClient,
    trigger_client: &'a TriggerClient,
    context: RuleEvaluationContext,
    planning_data_timestamp: DateTime,
}

impl<'a> Planner<'a> {
    fn new(
        snapshot: &StateSnapshot,
        command_client: &'a CommandClient,
        trigger_client: &'a TriggerClient,
    ) -> Result<Self> {
        let active_triggers = trigger_client
            .get_latest_triggers()?
            .into_iter()
            .filter(|t| t.is_active())
            .collect();

        Ok(Self {
            command_client,
            trigger_client,
            context: RuleEvaluationContext::new(snapshot.clone(), active_triggers),
            planning_data_timestamp: snapshot.timestamp(),
        })
    }

    async fn run(self, activations: &mut ActivationHistory) -> Result<()> {
        let resource_plans = crate::automation::domain::resource_plans();
        let mut active_trigger_ids = Vec::new();

        for (resource, rules) in &resource_plans {
            let history = activations.entry(resource.clone()).or_default();
            match self.evaluate_resource_plan(resource, rules, history).await {
                Ok(result) => {
                    if matches!(result, PlanResult::Executed(_)) {
                        TraceContext::current().set_ok();
                    }

                    if let Some(trigger_id) = result.trigger_id() {
                        active_trigger_ids.push(trigger_id.clone());
                    }
                }
                Err(error) => {
                    tracing::error!("Error evaluating resource plan for {}: {:?}", resource, error);
                    TraceContext::current().set_error(error.to_string());
                }
            }
        }

        self.update_triggers(active_trigger_ids)
    }

    #[tracing::instrument(
        name = "process_resource",
        skip(self, rules, history),
        fields(resource = %resource, otel.name = %resource)
    )]
    async fn evaluate_resource_plan(
        &self,
        resource: &CommandTarget,
        rules: &[HomeAction],
        history: &mut HashMap<ExternalId, DateTime>,
    ) -> Result<PlanResult> {
        let context = self.context.with_activations(history);
        for action in rules {
            match self.process_action(resource, action, &context, history).await {
                Ok(Some(result)) => {
                    if matches!(result, PlanResult::Executed(_)) {
                        TraceContext::current().set_ok();
                    }
                    return Ok(result);
                }
                Ok(None) => {}
                Err(error) => {
                    TraceContext::current().set_error(error.to_string());
                    return Err(error);
                }
            }
        }

        Ok(PlanResult::Skipped)
    }

    #[tracing::instrument(
        name = "process_action",
        skip_all,
        fields(resource = %resource, action = %action, otel.name = %action)
    )]
    async fn process_action(
        &self,
        resource: &CommandTarget,
        action: &HomeAction,
        context: &RuleEvaluationContext,
        history: &mut HashMap<ExternalId, DateTime>,
    ) -> Result<Option<PlanResult>> {
        let trace = TraceContext::current();
        let decision = evaluate_action(resource, action, context, history).inspect_err(|error| {
            tracing::error!("Error evaluating action {}: {:?}", action, error);
            trace.set_error(error.to_string());
        })?;
        let Some((command, trigger_id)) = decision else {
            return Ok(None);
        };
        trace.set_ok();
        Ok(Some(self.execute_command(trigger_id, command, action.ext_id()).await))
    }

    async fn execute_command(
        &self,
        trigger_id: Option<UserTriggerId>,
        command: Command,
        source: ExternalId,
    ) -> PlanResult {
        match self
            .command_client
            .execute(command, source, trigger_id.clone(), self.context.inner())
            .await
        {
            Ok(CommandExecutionResult::Executed) => {
                TraceContext::current().set_ok();
                PlanResult::Executed(trigger_id)
            }
            Ok(
                CommandExecutionResult::Debounced
                | CommandExecutionResult::AlreadyReflected
                | CommandExecutionResult::AlreadyExecuted,
            ) => {
                TraceContext::current().set_ok();
                PlanResult::Active(trigger_id)
            }
            Err(error) => {
                TraceContext::current().set_error(error.to_string());
                PlanResult::Active(trigger_id)
            }
        }
    }

    fn update_triggers(&self, active_trigger_ids: Vec<UserTriggerId>) -> anyhow::Result<()> {
        if !active_trigger_ids.is_empty() {
            self.trigger_client
                .set_triggers_active_from_if_unset(&active_trigger_ids)?;
        }

        self.trigger_client
            .disable_triggers_before_except(self.planning_data_timestamp, &active_trigger_ids)
            .map(|_| ())
    }
}

fn evaluate_action(
    resource: &CommandTarget,
    action: &HomeAction,
    context: &RuleEvaluationContext,
    history: &mut HashMap<ExternalId, DateTime>,
) -> Result<Option<(Command, Option<UserTriggerId>)>> {
    let decision = match action.evaluate(context)? {
        RuleResult::ExecuteDefault => resource.to_default_command().map(|command| (command, None)),
        RuleResult::Execute(command) => Some((command, None)),
        RuleResult::ExecuteTrigger(command, id) => Some((command, Some(id))),
        RuleResult::Skip => None,
    };
    if decision.is_some() {
        history.insert(action.ext_id(), context.inner().timestamp());
    }
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::domain::resource_plans;

    #[test]
    fn default_claim_is_visible_only_on_its_resource_in_the_next_run() -> Result<()> {
        let plans = resource_plans();
        let mut history = ActivationHistory::new();
        let first = RuleEvaluationContext::new(StateSnapshot::default(), vec![]);
        let action = plans[0].1.last().unwrap();
        let mut targets = plans
            .iter()
            .map(|(target, _)| target)
            .filter(|target| target.to_default_command().is_some());
        let target = targets.next().unwrap();
        let other = targets.next().unwrap();
        let no_default = plans
            .iter()
            .map(|(target, _)| target)
            .find(|target| target.to_default_command().is_none())
            .unwrap();
        for resource in [target, no_default] {
            evaluate_action(resource, action, &first, history.entry(resource.clone()).or_default())?;
        }
        assert_eq!(first.last_activation(action), None);
        let next = RuleEvaluationContext::new(StateSnapshot::default(), vec![]);
        for (resource, expected) in [
            (target, Some(first.inner().timestamp())),
            (other, None),
            (no_default, None),
        ] {
            assert_eq!(
                next.with_activations(history.entry(resource.clone()).or_default())
                    .last_activation(action),
                expected
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod heating_tests;
