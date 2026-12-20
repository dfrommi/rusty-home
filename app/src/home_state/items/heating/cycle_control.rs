use crate::{
    core::{domain::Radiator, range::Range, unit::DegreeCelsius},
    home_state::{
        AdjustmentDirection, HeatingActive, HeatingMode, HeatingSetPoint, TargetHeatingMode, ValveOpeningAdjustment,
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
        if matches!(ctx.get(TargetHeatingMode::HeatingZone(zone))?.value, HeatingMode::Off { .. }) {
            tracing::debug!(%radiator, reason="mode_off", "Heating not permitted");
            return Some(false);
        }
        let target = ctx.get(HeatingSetPoint::HeatingZone(zone))?.value;
        if target.contains(&DegreeCelsius(0.0)) {
            tracing::debug!(%radiator, %target, reason="disabled_range", "Heating not permitted");
            return Some(false);
        }
        let current = ctx.get(zone.room_temperature())?.value;

        let adjustment = ctx
            .get(ValveOpeningAdjustment::RadiatorTemperature(radiator))
            .map(|v| v.value);
        let (permitted, reason) = heating_permission(&target, current, adjustment);
        tracing::debug!(%radiator, %target, %current, ?adjustment, ?permitted, reason,
            "Evaluated heating permission");
        permitted
    }
}

fn heating_permission(
    target: &Range<DegreeCelsius>,
    current: DegreeCelsius,
    adjustment: Option<AdjustmentDirection>,
) -> (Option<bool>, &'static str) {
    if current >= *target.to() {
        return (Some(false), "upper_bound");
    }
    match adjustment {
        Some(AdjustmentDirection::MustOff) => (Some(false), "cooldown"),
        Some(_) => (Some(true), "below_upper_bound"),
        None => (None, "missing_surface_adjustment"),
    }
}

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
        let target = ctx.get(HeatingSetPoint::HeatingZone(radiator.heating_zone()))?.value;
        let current = ctx.get(radiator.heating_zone().room_temperature())?.value;
        let heating = ctx.get(HeatingActive::Radiator(radiator)).map(|v| v.value);
        let (required, reason) = heating_required(&target, current, heating);
        tracing::debug!(%radiator, %target, %current, ?heating, ?required, reason,
            "Evaluated heating requirement");
        required
    }
}

fn heating_required(
    target: &Range<DegreeCelsius>,
    current: DegreeCelsius,
    heating: Option<bool>,
) -> (Option<bool>, &'static str) {
    if current <= *target.from() {
        (Some(true), "lower_bound")
    } else {
        (heating, "follow_activity")
    }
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
        // to ValveOpeningAdjustment::RoomTemperatureIn15Minutes for non-blocking demand tuning.
        assert_eq!(heating_permission(&band, C(20.1), Some(Hold)).0, Some(true));
    }

    #[test]
    fn current_temperature_and_cooldown_are_decisive_stops() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(heating_permission(&band, C(21.0), None).0, Some(false));
        assert_eq!(heating_permission(&band, C(19.9), Some(MustOff)).0, Some(false));
        assert_eq!(heating_permission(&band, C(19.9), Some(Hold)).0, Some(true));
        assert_eq!(heating_permission(&band, C(19.9), None).0, None);
    }

    #[test]
    fn follow_activity_inside_the_band_but_start_at_the_lower_bound_even_without_activity_data() {
        let band = Range::new(C(20.0), C(21.0));
        for heating in [Some(false), Some(true), None] {
            assert_eq!(heating_required(&band, C(20.1), heating).0, heating);
            assert_eq!(heating_required(&band, C(20.0), heating).0, Some(true));
        }
    }
}
