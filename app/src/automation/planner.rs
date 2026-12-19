use anyhow::Result;
use infrastructure::TraceContext;
use std::collections::HashMap;
use tracing::Instrument;

use crate::automation::{HomeAction, RuleEvaluationContext, RuleResult};
use crate::command::{Command, CommandClient, CommandExecutionResult, CommandTarget};
use crate::core::{id::ExternalId, time::DateTime};
use crate::home_state::StateSnapshot;
use crate::trigger::{TriggerClient, UserTriggerId};

type ActionHistory = HashMap<ExternalId, DateTime>;
pub type ActivationHistory = HashMap<CommandTarget, ActionHistory>;

pub struct Decision {
    source: ExternalId,
    pub command: Command,
    pub trigger_id: Option<UserTriggerId>,
    // Keep the winning action open so execution stays under it in Grafana.
    action_span: tracing::Span,
}

#[derive(Default)]
struct PlanResult {
    executed: bool,
    trigger_id: Option<UserTriggerId>,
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
    let active_triggers = trigger_client
        .get_latest_triggers()?
        .into_iter()
        .filter(|t| t.is_active())
        .collect();
    let context = RuleEvaluationContext::new(snapshot.clone(), active_triggers);
    let mut active_trigger_ids = Vec::new();

    for (resource, rules) in crate::automation::resource_plans() {
        let history = activations.entry(resource.clone()).or_default();
        match process_resource(&resource, &rules, &context, history, command_client).await {
            Ok(result) => {
                if result.executed {
                    TraceContext::current().set_ok();
                }
                if let Some(id) = result.trigger_id {
                    active_trigger_ids.push(id);
                }
            }
            Err(error) => {
                tracing::error!("Error evaluating resource plan for {}: {:?}", resource, error);
                TraceContext::current().set_error(error.to_string());
            }
        }
    }

    update_triggers(trigger_client, snapshot.timestamp(), &active_trigger_ids)
        .inspect_err(|error| TraceContext::current().set_error(error.to_string()))?;
    tracing::info!("Planning done");
    Ok(())
}

#[tracing::instrument(name = "process_resource", skip_all, fields(resource = %resource, otel.name = %resource))]
async fn process_resource(
    resource: &CommandTarget,
    rules: &[HomeAction],
    context: &RuleEvaluationContext,
    history: &mut ActionHistory,
    command_client: &CommandClient,
) -> Result<PlanResult> {
    let decision = select_and_record(resource, rules, context, history)
        .inspect_err(|error| TraceContext::current().set_error(error.to_string()))?;
    let Some(decision) = decision else {
        return Ok(PlanResult::default());
    };

    let trace = TraceContext::for_span(&decision.action_span);
    let outcome = command_client
        .execute(
            decision.command,
            decision.source,
            decision.trigger_id.clone(),
            context.snapshot(),
        )
        .instrument(decision.action_span)
        .await;
    if let Err(error) = &outcome {
        trace.set_error(error.to_string());
    } else {
        trace.set_ok();
    }
    let executed = matches!(outcome, Ok(CommandExecutionResult::Executed));
    if executed {
        TraceContext::current().set_ok();
    }
    // A selected trigger stays active even if dispatch failed or was suppressed.
    Ok(PlanResult {
        executed,
        trigger_id: decision.trigger_id,
    })
}

fn select_and_record(
    resource: &CommandTarget,
    rules: &[HomeAction],
    context: &RuleEvaluationContext,
    history: &mut ActionHistory,
) -> Result<Option<Decision>> {
    let decision = decide(resource, rules, &context.with_activations(history))?;
    if let Some(winner) = &decision {
        history.insert(winner.source.clone(), context.snapshot().timestamp());
    }
    Ok(decision)
}

pub fn decide(
    resource: &CommandTarget,
    rules: &[HomeAction],
    context: &RuleEvaluationContext,
) -> Result<Option<Decision>> {
    for action in rules {
        let span = tracing::info_span!("process_action", resource = %resource, action = %action, otel.name = %action)
            .entered();
        let result = action.evaluate(context).inspect_err(|error| {
            tracing::error!("Error evaluating action {}: {:?}", action, error);
            TraceContext::current().set_error(error.to_string());
        })?;
        let (command, trigger_id) = match result {
            RuleResult::Skip => continue,
            RuleResult::ExecuteDefault => {
                let Some(command) = resource.to_default_command() else {
                    continue;
                };
                (command, None)
            }
            RuleResult::Execute(command) => (command, None),
            RuleResult::ExecuteTrigger(command, id) => (command, Some(id)),
        };
        TraceContext::current().set_ok();
        return Ok(Some(Decision {
            source: action.ext_id(),
            command,
            trigger_id,
            action_span: span.exit(),
        }));
    }
    Ok(None)
}

fn update_triggers(client: &TriggerClient, snapshot_time: DateTime, active: &[UserTriggerId]) -> Result<()> {
    if !active.is_empty() {
        client.set_triggers_active_from_if_unset(active)?;
    }
    client.disable_triggers_before_except(snapshot_time, active)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        automation::{
            action::{Dehumidify, FollowDefaultSetting},
            resource_plans,
        },
        command::{PowerToggle, SetPowerTarget},
        core::timeseries::{DataFrame, DataPoint},
        home_state::{HomeStateId, HomeStateValue, RiskOfMould, StateCalculationResult},
        t,
    };

    #[test]
    fn bathroom_mould_risk_turns_power_on_and_no_risk_falls_through_to_off() -> Result<()> {
        let target = SetPowerTarget {
            device: PowerToggle::Dehumidifier,
        };
        let rules = [Dehumidify::Bathroom.into(), FollowDefaultSetting::GlobalDefault.into()];
        for risk in [true, false] {
            let value = HomeStateValue::RiskOfMould(RiskOfMould::Bathroom, risk);
            let data = HashMap::from([(HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, t!(now))]))]);
            let snapshot = StateSnapshot::new(StateCalculationResult::new(t!(now), data));
            let ctx = RuleEvaluationContext::new(snapshot, vec![]);
            let mut history = ActionHistory::new();
            let decision = select_and_record(&target.clone().into(), &rules, &ctx, &mut history)?
                .ok_or_else(|| anyhow::anyhow!("Expected a dehumidifier command"))?;
            assert_eq!(decision.command, Command::SetPower(target.to_command(risk)));
            assert_eq!(history.len(), 1);
            let winner = if risk { &rules[0] } else { &rules[1] };
            assert_eq!(history.get(&winner.ext_id()), Some(&ctx.snapshot().timestamp()));
        }
        Ok(())
    }

    #[test]
    fn missing_mould_risk_stops_the_plan_without_claiming_the_default() {
        let target = SetPowerTarget {
            device: PowerToggle::Dehumidifier,
        }
        .into();
        let rules = [Dehumidify::Bathroom.into(), FollowDefaultSetting::GlobalDefault.into()];
        let ctx = RuleEvaluationContext::new(StateSnapshot::default(), vec![]);
        let mut history = ActionHistory::new();
        assert!(select_and_record(&target, &rules, &ctx, &mut history).is_err());
        assert!(history.is_empty());
    }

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
            select_and_record(
                resource,
                std::slice::from_ref(action),
                &first,
                history.entry(resource.clone()).or_default(),
            )?;
        }
        assert_eq!(first.last_activation(action), None);
        let next = RuleEvaluationContext::new(StateSnapshot::default(), vec![]);
        for (resource, expected) in [
            (target, Some(first.snapshot().timestamp())),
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
