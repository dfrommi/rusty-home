use crate::{
    core::time::{DateTime, Duration},
    device_state::DeviceStateClient,
    home_state::HomeStateId,
    trigger::TriggerClient,
};

mod context;
mod result;
mod snapshot;

pub use context::DerivedStateProvider;
pub use context::StateCalculationContext;
pub use result::StateCalculationResult;

pub use snapshot::StateSnapshot;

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
