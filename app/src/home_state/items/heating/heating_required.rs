use crate::{
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius, Percent},
    },
    home_state::{
        HeatingPermitted, SetPoint,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingRequired {
    Radiator(Radiator),
}

pub struct HeatingRequiredStateProvider;

impl DerivedStateProvider<HeatingRequired, bool> for HeatingRequiredStateProvider {
    fn calculate_current(&self, id: HeatingRequired, ctx: &StateCalculationContext) -> Option<bool> {
        let HeatingRequired::Radiator(radiator) = id;
        if !ctx.get(HeatingPermitted::Radiator(radiator))?.value {
            return Some(false);
        }
        let target = ctx.get(SetPoint::Target(radiator))?.value;
        let current = ctx.get(radiator.heating_zone().room_temperature())?.value;
        let heating = ctx
            .get(radiator.current_heating_demand())
            .map(|v| v.value > Percent(0.0));
        let required = heating_required(&target, current, heating);
        tracing::debug!(%radiator, %target, %current, ?heating, ?required,
            "Heating cycle for {radiator}: reported {heating:?}, requested {required:?}");
        required
    }
}

fn heating_required(target: &Range<DegreeCelsius>, current: DegreeCelsius, heating: Option<bool>) -> Option<bool> {
    if current <= *target.from() { Some(true) } else { heating }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DegreeCelsius as C;

    #[test]
    fn follow_activity_inside_the_band_but_start_at_the_lower_bound_even_without_activity_data() {
        let band = Range::new(C(20.0), C(21.0));
        for heating in [Some(false), Some(true), None] {
            assert_eq!(heating_required(&band, C(20.1), heating), heating);
            assert_eq!(heating_required(&band, C(20.0), heating), Some(true));
        }
    }
}
