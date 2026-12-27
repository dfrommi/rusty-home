use super::resource_plan::ResourcePlan;
use anyhow::Result;
use infrastructure::TraceContext;
use tracing::Instrument;

use crate::automation::{HomeAction, RuleEvaluationContext, RuleResult};
use crate::command::{Command, CommandClient, CommandExecutionResult, CommandTarget};
use crate::core::id::ExternalId;
use crate::home_state::StateSnapshot;
use crate::trigger::{TriggerClient, UserTriggerId};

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
    plans: &[ResourcePlan],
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

    for ResourcePlan {
        target: resource,
        rules,
    } in plans
    {
        match process_resource(resource, rules, &context, command_client).await {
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

    trigger_client
        .update_active_triggers(snapshot.timestamp(), &active_trigger_ids)
        .inspect_err(|error| TraceContext::current().set_error(error.to_string()))?;
    tracing::info!("Planning done");
    Ok(())
}

#[tracing::instrument(name = "process_resource", skip_all, fields(resource = %resource, otel.name = %resource))]
async fn process_resource(
    resource: &CommandTarget,
    rules: &[HomeAction],
    context: &RuleEvaluationContext,
    command_client: &CommandClient,
) -> Result<PlanResult> {
    let decision =
        decide(resource, rules, context).inspect_err(|error| TraceContext::current().set_error(error.to_string()))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        automation::action::{Dehumidify, FollowDefaultSetting},
        command::{PowerToggle, SetPowerTarget},
        core::timeseries::{DataFrame, DataPoint},
        home_state::{HomeStateId, HomeStateValue, RiskOfMould, StateCalculationResult},
        t,
    };
    use std::collections::HashMap;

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
            let decision = decide(&target.clone().into(), &rules, &ctx)?
                .ok_or_else(|| anyhow::anyhow!("Expected a dehumidifier command"))?;
            assert_eq!(decision.command, Command::SetPower(target.to_command(risk)));
            let winner = if risk { &rules[0] } else { &rules[1] };
            assert_eq!(decision.source, winner.ext_id());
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
        assert!(decide(&target, &rules, &ctx).is_err());
    }
}

#[cfg(test)]
mod heating_tests;
