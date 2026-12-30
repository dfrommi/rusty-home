use r#macro::{EnumVariants, Id};

use crate::{core::unit::FanSpeed, home_state::calc::StateCalculationContext};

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
pub enum FanActivity {
    BedroomDehumidifier,
    LivingRoomAirPurifier,
}

pub(super) fn calculate(id: FanActivity, ctx: &StateCalculationContext) -> Option<FanSpeed> {
    use crate::device_state::FanActivity as DeviceFanActivity;

    ctx.device_state(match id {
        FanActivity::BedroomDehumidifier => DeviceFanActivity::BedroomDehumidifier,
        FanActivity::LivingRoomAirPurifier => DeviceFanActivity::LivingRoomAirPurifier,
    })
    .map(|dp| dp.value)
}
