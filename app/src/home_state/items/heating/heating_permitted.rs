use crate::{
    core::{domain::Radiator, range::Range, unit::DegreeCelsius},
    home_state::{
        AdjustmentDirection, HeatingMode, HeatingSetPoint, TargetHeatingMode, ValveOpeningAdjustment,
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
        let zone = radiator.heating_zone();
        if matches!(ctx.get(TargetHeatingMode::HeatingZone(zone))?.value, HeatingMode::Off(_)) {
            return Some(false);
        }
        let target = ctx.get(HeatingSetPoint::HeatingZone(zone))?.value;
        if target.contains(&DegreeCelsius(0.0)) {
            tracing::debug!(%radiator, %target, "Heating disabled by target range for {radiator}");
            return Some(false);
        }
        let current = ctx.get(zone.room_temperature())?.value;

        let adjustment = ctx
            .get(ValveOpeningAdjustment::RadiatorTemperature(radiator))
            .map(|v| v.value);
        let permitted = heating_permitted(&target, current, adjustment.clone());
        tracing::debug!(%radiator, %target, %current, ?adjustment, ?permitted,
            "Heating permitted for {radiator}: {permitted:?}");
        permitted
    }
}

fn heating_permitted(
    target: &Range<DegreeCelsius>,
    current: DegreeCelsius,
    adjustment: Option<AdjustmentDirection>,
) -> Option<bool> {
    if current >= *target.to() || adjustment == Some(AdjustmentDirection::MustOff) {
        return Some(false);
    }
    adjustment?;
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use AdjustmentDirection::{Hold, MustOff};
    use DegreeCelsius as C;

    #[test]
    fn room_forecast_is_not_required_for_permission() {
        let band = Range::new(C(20.0), C(21.0));
        // The forecast is deliberately not an input to permission. It remains an input
        // to ValveOpeningAdjustment::SetpointIn15Minutes for non-blocking demand tuning.
        assert_eq!(heating_permitted(&band, C(20.1), Some(Hold)), Some(true));
    }

    #[test]
    fn current_temperature_and_cooldown_are_decisive_stops() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(heating_permitted(&band, C(21.0), None), Some(false));
        assert_eq!(heating_permitted(&band, C(19.9), Some(MustOff)), Some(false));
        assert_eq!(heating_permitted(&band, C(19.9), Some(Hold)), Some(true));
        assert_eq!(heating_permitted(&band, C(19.9), None), None);
    }
}
