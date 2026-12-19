use super::HomeAction;
use crate::{
    core::{id::ExternalId, time::DateTime, timeseries::DataPoint},
    home_state::{HomeStateId, HomeStateItem, StateSnapshot},
    trigger::{UserTriggerExecution, UserTriggerTarget},
};
use anyhow::Result;
use infrastructure::TraceContext;
use std::collections::HashMap;

pub type ActionHistory = HashMap<ExternalId, DateTime>;

#[derive(Clone)]
pub struct RuleEvaluationContext {
    activations: ActionHistory,
    snapshot: StateSnapshot,
    active_triggers: HashMap<UserTriggerTarget, UserTriggerExecution>,
}

impl RuleEvaluationContext {
    pub fn new(snapshot: StateSnapshot, active_triggers: Vec<UserTriggerExecution>) -> Self {
        let triggers_by_target = active_triggers
            .into_iter()
            .map(|trigger| (trigger.trigger.target(), trigger))
            .collect();

        Self {
            activations: HashMap::new(),
            snapshot,
            active_triggers: triggers_by_target,
        }
    }

    pub fn with_activations(&self, activations: &ActionHistory) -> Self {
        Self {
            activations: activations.clone(),
            ..self.clone()
        }
    }

    pub fn last_activation<A: Clone + Into<HomeAction>>(&self, action: &A) -> Option<DateTime> {
        self.activations.get(&action.clone().into().ext_id()).copied()
    }

    pub fn snapshot(&self) -> &StateSnapshot {
        &self.snapshot
    }

    pub fn current_dp<S>(&self, id: S) -> Result<DataPoint<S::Type>>
    where
        S: Into<HomeStateId> + HomeStateItem + Clone + Into<ExternalId>,
        S::Type: std::fmt::Display,
    {
        let ext_id: ExternalId = id.clone().into();
        let span = tracing::trace_span!(
            "get_home_state",
            otel.name = tracing::field::Empty,
            home_state = ext_id.to_string(),
            dp.value = tracing::field::Empty,
            dp.timestamp = tracing::field::Empty,
            dp.elapsed = tracing::field::Empty,
        );
        let _enter = span.enter();

        let result = self
            .snapshot
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("Current value for state {:?} not found", ext_id));

        record_state_lookup(&span, &ext_id, &result);
        result
    }

    pub fn current<S>(&self, id: S) -> Result<S::Type>
    where
        S: Into<HomeStateId> + HomeStateItem + Clone + Into<ExternalId>,
        S::Type: std::fmt::Display,
    {
        self.current_dp(id).map(|dp| dp.value)
    }

    pub fn latest_trigger(&self, target: UserTriggerTarget) -> Option<&UserTriggerExecution> {
        let span = tracing::trace_span!(
            "get_latest_user_trigger",
            otel.name = tracing::field::Empty,
            trigger_target = target.to_string(),
            trigger_id = tracing::field::Empty,
            trigger_timestamp = tracing::field::Empty,
            trigger_elapsed = tracing::field::Empty,
        );
        let _enter = span.enter();

        let result = self.active_triggers.get(&target);

        span.record("otel.name", target.to_string());
        if let Some(trigger) = result {
            span.record("trigger_id", trigger.id.to_string());
            span.record("trigger_timestamp", trigger.timestamp.to_iso_string());
            span.record("trigger_elapsed", trigger.timestamp.elapsed().to_iso_string());
            TraceContext::for_span(&span).set_ok();
        }

        result
    }
}

fn record_state_lookup<T: std::fmt::Display>(span: &tracing::Span, id: &ExternalId, result: &Result<DataPoint<T>>) {
    if let Ok(dp) = result {
        span.record("otel.name", format!("{} - {}", id, dp.value));
        span.record("dp.value", dp.value.to_string());
        span.record("dp.timestamp", dp.timestamp.to_iso_string());
        span.record("dp.elapsed", dp.timestamp.elapsed().to_iso_string());
        TraceContext::for_span(span).set_ok();
    } else {
        span.record("otel.name", id.to_string());
        TraceContext::for_span(span).set_error(format!("{} not found", id));
    }
}
