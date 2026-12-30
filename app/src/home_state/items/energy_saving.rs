use r#macro::{EnumVariants, Id};

use crate::home_state::calc::StateCalculationContext;

#[derive(
    Debug,
    Copy,
    Clone,
    Hash,
    Eq,
    PartialEq,
    serde::Serialize,
    serde::Deserialize,
    derive_more::Display,
    Id,
    EnumVariants,
)]
#[serde(rename_all = "snake_case")]
pub enum EnergySaving {
    LivingRoomTv,
}

pub(super) fn calculate(id: EnergySaving, ctx: &StateCalculationContext) -> Option<bool> {
    use crate::device_state::EnergySaving as DeviceEnergySaving;

    ctx.device_state(match id {
        EnergySaving::LivingRoomTv => DeviceEnergySaving::LivingRoomTv,
    })
    .map(|dp| dp.value)
}
