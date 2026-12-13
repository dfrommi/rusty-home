use crate::{
    core::{domain::Radiator, unit::Percent},
    home_state::calc::{DerivedStateProvider, StateCalculationContext},
    t,
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum ValveOpening {
    Effective(Radiator),
    Configured(Radiator),
    Target(Radiator),
    BarelyWarm(Radiator),
}

pub struct ValveOpeningStateProvider;

impl DerivedStateProvider<ValveOpening, Percent> for ValveOpeningStateProvider {
    fn calculate_current(&self, id: ValveOpening, ctx: &StateCalculationContext) -> Option<Percent> {
        match id {
            ValveOpening::Effective(radiator) => {
                ctx.device_state(crate::device_state::EffectiveValveOpening::Radiator(radiator))?
                    .value
            }
            ValveOpening::Configured(radiator) => {
                ctx.device_state(crate::device_state::ValveOpeningLimit::Radiator(radiator))?
                    .value
            }
            ValveOpening::Target(radiator) => return super::target_valve_opening::target_valve_opening(radiator, ctx),
            ValveOpening::BarelyWarm(radiator) => {
                let radiator_temperatures = ctx.all_since(radiator.surface_temperature(), t!(3 hours ago))?;
                let room_temperatures = ctx.all_since(radiator.room_temperature(), t!(3 hours ago))?;
                let openings = ctx.all_since(radiator.effective_valve_opening(), t!(3 hours ago))?;
                super::barely_warm_opening::estimate(&radiator, radiator_temperatures, room_temperatures, openings)
            }
        }
        .into()
    }
}
