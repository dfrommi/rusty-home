use crate::{
    core::{domain::Radiator, range::Range, unit::DegreeCelsius},
    home_state::{
        AdjustmentDirection, SetPoint, TargetHeatingAdjustment, Temperature,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingPermitted {
    Radiator(Radiator),
}

pub struct HeatingPermittedStateProvider;

impl DerivedStateProvider<HeatingPermitted, bool> for HeatingPermittedStateProvider {
    fn calculate_current(&self, id: HeatingPermitted, ctx: &StateCalculationContext) -> Option<bool> {
        let HeatingPermitted::Radiator(radiator) = id;
        let target = ctx.get(SetPoint::Target(radiator))?.value;
        if target.contains(&DegreeCelsius(0.0)) {
            tracing::debug!(%radiator, %target, "Heating disabled by target range for {radiator}");
            return Some(false);
        }
        let zone = radiator.heating_zone();
        let current = ctx.get(zone.room_temperature())?.value;

        let adjustment = ctx.get(TargetHeatingAdjustment::Radiator(radiator)).map(|v| v.value);
        let forecast = ctx.get(Temperature::RoomIn15Minutes(zone.room())).map(|v| v.value);
        let permitted = heating_permitted(&target, current, forecast, adjustment.clone());
        tracing::debug!(%radiator, %target, %current, ?forecast, ?adjustment, ?permitted,
            "Heating permitted for {radiator}: {permitted:?}");
        permitted
    }
}

fn heating_permitted(
    target: &Range<DegreeCelsius>,
    current: DegreeCelsius,
    forecast: Option<DegreeCelsius>,
    adjustment: Option<AdjustmentDirection>,
) -> Option<bool> {
    if current >= *target.to()
        || adjustment == Some(AdjustmentDirection::MustOff)
        || forecast.is_some_and(|t| t >= *target.to())
    {
        return Some(false);
    }
    adjustment?;
    forecast?;
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use AdjustmentDirection::{Hold, MustOff};
    use DegreeCelsius as C;

    #[test]
    fn a_falling_forecast_permits_heat_inside_the_band() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(heating_permitted(&band, C(20.1), Some(C(19.8)), Some(Hold)), Some(true));
    }

    #[test]
    fn any_stop_is_decisive_even_with_other_inputs_missing() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(heating_permitted(&band, C(21.0), None, None), Some(false));
        assert_eq!(heating_permitted(&band, C(19.9), Some(C(21.0)), None), Some(false));
        assert_eq!(heating_permitted(&band, C(19.9), None, Some(MustOff)), Some(false));
        assert_eq!(heating_permitted(&band, C(19.9), None, Some(Hold)), None);
        assert_eq!(heating_permitted(&band, C(19.9), Some(C(20.0)), None), None);
    }
}
