use r#macro::{EnumVariants, Id};

use crate::{core::unit::AllergenIndexValue, home_state::calc::StateCalculationContext};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum AllergenIndex {
    LivingRoom,
}

pub(super) fn calculate(id: AllergenIndex, ctx: &StateCalculationContext) -> Option<AllergenIndexValue> {
    use crate::device_state::AllergenIndex as DeviceAllergenIndex;

    ctx.device_state(match id {
        AllergenIndex::LivingRoom => DeviceAllergenIndex::LivingRoom,
    })
    .map(|dp| dp.value)
}
