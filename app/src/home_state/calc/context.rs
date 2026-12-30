use super::StateCalculationResult;
use std::collections::HashMap;

use infrastructure::TraceContext;
use moka::sync::Cache;
use rayon::prelude::*;

use crate::{
    core::{
        id::ExternalId,
        time::{DateTime, Duration},
        timeseries::{DataFrame, DataPoint},
    },
    device_state::{DeviceStateClient, DeviceStateId, DeviceStateItem},
    home_state::{HomeStateId, HomeStateItem, HomeStateValue, items},
    t,
    trigger::{TriggerClient, UserTriggerExecution, UserTriggerTarget},
};

mod memo;

pub struct StateCalculationContext {
    start_time: DateTime,
    device_state_client: DeviceStateClient,
    trigger_client: TriggerClient,
    current: Cache<HomeStateId, DataPoint<HomeStateValue>>,
    memo: memo::Memo,
    prev: StateCalculationResult,
    trace_contexts: HashMap<String, TraceContext>,
}

impl StateCalculationContext {
    pub fn new(
        device_state_client: DeviceStateClient,
        trigger_client: TriggerClient,
        previous: StateCalculationResult,
    ) -> Self {
        let start_time = t!(now);

        let mut trace_contexts: HashMap<String, TraceContext> = HashMap::new();
        if Self::tracing_enabled() {
            let root_span = TraceContext::current();

            for home_state_id in HomeStateId::variants().iter() {
                let ext_id_type = home_state_id.ext_id().type_name().to_string();
                if trace_contexts.contains_key(&ext_id_type) {
                    continue;
                }

                let span = tracing::trace_span!("calculate_home_state_type", otel.name = ext_id_type.as_str());
                root_span.make_parent_of(&span);
                trace_contexts.insert(ext_id_type.to_string(), TraceContext::for_span(&span));
            }
        }

        StateCalculationContext {
            start_time,
            device_state_client,
            trigger_client,
            current: Cache::new(HomeStateId::variants().len() as u64),
            memo: Default::default(),
            prev: previous,
            trace_contexts,
        }
    }
}

impl StateCalculationContext {
    /// Share an intermediate result (including `None`) for this update only.
    /// Use a distinct key type per calculation. Dependencies must be acyclic.
    pub(in crate::home_state) fn memoize<K, V>(&self, key: K, calculate: impl FnOnce() -> V) -> V
    where
        K: Eq + std::hash::Hash + Send + 'static,
        V: Clone + Send + Sync + 'static,
    {
        self.memo.get_or_init(key, calculate)
    }

    pub fn get<S>(&self, id: S) -> Option<DataPoint<S::Type>>
    where
        S: Into<HomeStateId> + HomeStateItem + Clone,
    {
        let state_value = self.get_home_state_value(id.clone().into())?;
        match id.try_downcast(state_value.value.clone()) {
            Ok(v) => Some(state_value.with(v)),
            Err(e) => {
                tracing::error!("Error converting home state {:?} to expected type: {}", state_value.value, e);
                None
            }
        }
    }

    #[allow(clippy::expect_used)]
    pub fn all_since<S>(&self, id: S, since: DateTime) -> Option<DataFrame<S::Type>>
    where
        S: Into<HomeStateId> + HomeStateItem + Clone,
    {
        let df = self.data_frame(id.clone().into(), since)?;
        Some(project(df, |value| {
            id.try_downcast(value)
                .expect("Internal error: State value projection failed in all_since")
        }))
    }

    #[allow(clippy::expect_used)]
    pub fn device_states<D>(&self, id: D, since: DateTime) -> Option<DataFrame<D::Type>>
    where
        D: Into<DeviceStateId> + DeviceStateItem + Clone,
    {
        let device_state_id = id.clone().into();
        let df = self
            .device_state_client
            .get_state_since(&device_state_id, since)
            .ok()??;

        Some(project(df, |value| {
            id.try_downcast(value)
                .expect("Internal error: Device state projection failed in device_states")
        }))
    }

    pub fn active_trigger(&self, target: UserTriggerTarget) -> Option<UserTriggerExecution> {
        self.latest_trigger(target).take_if(|exec| exec.is_active())
    }

    pub fn latest_trigger(&self, target: UserTriggerTarget) -> Option<UserTriggerExecution> {
        self.trigger_client.get_latest_trigger(&target).unwrap_or_else(|error| {
            tracing::error!(?target, %error, "Failed to load trigger for home state calculation");
            None
        })
    }

    pub fn device_state<D>(&self, id: D) -> Option<DataPoint<D::Type>>
    where
        D: Into<DeviceStateId> + DeviceStateItem + Clone,
    {
        let device_state_id: DeviceStateId = id.clone().into();
        let dp = self
            .device_state_client
            .get_latest_for_device(&device_state_id)
            .ok()
            .flatten()?;

        match id.try_downcast(dp.value.clone()) {
            Ok(v) => Some(DataPoint::new(v, dp.timestamp)),
            Err(e) => {
                tracing::error!("Error converting device state {:?} to expected type: {}", dp.value, e);
                None
            }
        }
    }

    pub fn trace(&self, id: impl Into<ExternalId>, item_name: &'static str, value: impl Into<f64>) {
        if !Self::tracing_enabled() {
            //skip tracing in shifted time contexts
            return;
        }

        let ext_context_id: ExternalId = id.into();

        infrastructure::meter::set(
            "home_state_calculation",
            value.into(),
            &[("item", item_name), ("home_state_id", &ext_context_id.to_string())],
        );
    }
}

impl StateCalculationContext {
    pub(super) fn calculate_state_data(
        self,
        ids: &[HomeStateId],
        keep: Duration,
        parallel: bool,
    ) -> StateCalculationResult {
        let cutoff = self.start_time - keep;
        if cutoff > self.start_time {
            return StateCalculationResult::new(self.start_time, HashMap::new());
        }
        let _span =
            parallel.then(|| tracing::trace_span!("collect_home_state_data", state_count = ids.len()).entered());
        let calculate = |&id: &HomeStateId| (id, self.get_home_state_value(id));
        let points = if parallel {
            ids.par_iter().map(calculate).collect()
        } else {
            ids.iter().map(calculate).collect()
        };

        // Calculations may read any previous series. Do not trim or update it until all readers finish.
        self.prev.commit(self.start_time, cutoff, points)
    }

    fn tracing_enabled() -> bool {
        !DateTime::is_shifted()
    }

    fn get_home_state_value(&self, id: HomeStateId) -> Option<DataPoint<HomeStateValue>> {
        // Moka coalesces concurrent calculations for the same id. This assumes
        // the calculation graph is acyclic; a cycle can block a waiter.
        self.current.optionally_get_with(id, || {
            let calculated_value = self.calculate_new_home_state_value(id)?;
            let previous_dp = self.prev.get_latest(id);

            // Reuse the previous timestamp when the value has not changed.
            Some(
                if let Some(previous_dp) = previous_dp
                    && previous_dp.value == calculated_value
                {
                    previous_dp
                } else {
                    DataPoint::new(calculated_value, self.start_time)
                },
            )
        })
    }
    fn calculate_new_home_state_value(&self, id: HomeStateId) -> Option<HomeStateValue> {
        let ext_id: ExternalId = id.into();

        //TODO maybe enter root?
        let span = if let Some(root_ctx) = self.trace_contexts.get(ext_id.type_name()) {
            let span = tracing::trace_span!(
                "calculate_home_state",
                otel.name = ext_id.variant_name(),
                home_state_id = id.ext_id().to_string(),
                cached = false,
            );
            root_ctx.make_parent_of(&span);
            span
        } else {
            tracing::Span::none()
        };
        let ctx = TraceContext::for_span(&span);
        let _enter = span.enter();

        let calculated_value = items::calculate(id, self);

        if let Some(ref value) = calculated_value {
            ctx.record("value", value.to_value_string());
        } else {
            tracing::warn!("Calculated home state value for {:?} is None", id);
            ctx.set_error("Calculated value is None");
            ctx.record("value", "None");
        }

        calculated_value
    }

    fn data_frame(&self, id: HomeStateId, since: DateTime) -> Option<DataFrame<HomeStateValue>> {
        if self.start_time < since {
            return None;
        }

        let mut df = self.prev.data_frame(id, since).unwrap_or_default();

        if let Some(dp) = self.get_home_state_value(id) {
            df.insert(dp);
        }

        if df.is_empty() { None } else { Some(df) }
    }
}

fn project<T: Clone, U: Clone>(df: DataFrame<T>, convert: impl Fn(T) -> U) -> DataFrame<U> {
    DataFrame::new(df.into_iter().map(|dp| DataPoint::new(convert(dp.value), dp.timestamp)))
}

#[cfg(test)]
mod heating_tests;
