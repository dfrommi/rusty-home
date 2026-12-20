use crate::{
    core::time::{DateTime, DateTimeRange, Duration},
    device_state::DeviceStateClient,
    home_state::HomeStateId,
    t,
    trigger::TriggerClient,
};

mod context;
mod result;
mod snapshot;

pub use context::DerivedStateProvider;
pub use context::StateCalculationContext;
pub use result::StateCalculationResult;

pub use snapshot::StateSnapshot;

pub async fn bootstrap_context(
    duration: Duration,
    device_state: DeviceStateClient,
    trigger_client: TriggerClient,
) -> anyhow::Result<StateCalculationResult> {
    let range = DateTimeRange::of_last(duration.clone());

    let mut current = None;

    for next_dt in range.step_by(t!(30 seconds)) {
        let result = next_dt
            .eval_timeshifted(async {
                calculate_next_result(
                    duration.clone(),
                    current.take().unwrap_or_default(),
                    device_state.clone(),
                    trigger_client.clone(),
                )
            })
            .await;

        tracing::trace!("Bootstrapping context for {}", result.timestamp());
        current = Some(result);
    }

    current.ok_or_else(|| anyhow::anyhow!("Failed to bootstrap context"))
}

pub fn calculate_next_result(
    keep: Duration,
    current: StateCalculationResult,
    device_state_client: DeviceStateClient,
    trigger_client: TriggerClient,
) -> StateCalculationResult {
    // FIXED_NOW is a Tokio task-local and is not inherited by Rayon workers.
    let parallel = !DateTime::is_shifted();
    let ctx = StateCalculationContext::new(device_state_client, trigger_client, current);
    let ids = HomeStateId::variants();
    ctx.calculate_state_data(&ids, keep, parallel)
}
