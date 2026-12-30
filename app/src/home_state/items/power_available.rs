use r#macro::{EnumVariants, Id};

use crate::home_state::calc::StateCalculationContext;

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, EnumVariants, Id)]
pub enum PowerAvailable {
    BedroomAirPurifier,
    Dehumidifier,
    LivingRoomNotificationLight,
    InfraredHeater,
    LivingRoomTv,
    LivingRoomTvAmbilight,
    WashingMachine,
}

pub(super) fn calculate(id: PowerAvailable, ctx: &StateCalculationContext) -> Option<bool> {
    use crate::device_state::PowerAvailable as DevicePowerAvailable;

    ctx.device_state(match id {
        PowerAvailable::BedroomAirPurifier => DevicePowerAvailable::BedroomAirPurifier,
        PowerAvailable::Dehumidifier => DevicePowerAvailable::Dehumidifier,
        PowerAvailable::LivingRoomNotificationLight => DevicePowerAvailable::LivingRoomNotificationLight,
        PowerAvailable::InfraredHeater => DevicePowerAvailable::InfraredHeater,
        PowerAvailable::LivingRoomTv => DevicePowerAvailable::LivingRoomTv,
        PowerAvailable::LivingRoomTvAmbilight => DevicePowerAvailable::LivingRoomTvAmbilight,
        PowerAvailable::WashingMachine => DevicePowerAvailable::WashingMachine,
    })
    .map(|dp| dp.value)
}
