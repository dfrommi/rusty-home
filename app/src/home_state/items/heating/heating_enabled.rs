use crate::{
    core::domain::Radiator,
    home_state::calc::{DerivedStateProvider, StateCalculationContext},
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingEnabled {
    Radiator(Radiator),
}

pub struct HeatingEnabledStateProvider;

impl DerivedStateProvider<HeatingEnabled, bool> for HeatingEnabledStateProvider {
    fn calculate_current(&self, id: HeatingEnabled, ctx: &StateCalculationContext) -> Option<bool> {
        let HeatingEnabled::Radiator(radiator) = id;
        ctx.device_state(crate::device_state::HeatingEnabled::Radiator(radiator))
            .map(|dp| dp.value)
    }
}
