use crate::{
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius, Percent},
    },
    home_state::{
        AdjustmentDirection, SetPoint, TargetHeatingAdjustment, Temperature,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum TargetHeatingActive {
    Radiator(Radiator),
}

pub struct TargetHeatingActiveStateProvider;

impl DerivedStateProvider<TargetHeatingActive, bool> for TargetHeatingActiveStateProvider {
    fn calculate_current(&self, id: TargetHeatingActive, ctx: &StateCalculationContext) -> Option<bool> {
        let TargetHeatingActive::Radiator(radiator) = id;
        let target = ctx.get(SetPoint::Target(radiator))?.value;
        if target.contains(&DegreeCelsius(0.0)) {
            tracing::debug!(%radiator, %target, "Heating disabled by target range for {radiator}");
            return Some(false);
        }
        let zone = radiator.heating_zone();
        let current = ctx.get(zone.room_temperature())?.value;

        let adjustment = ctx.get(TargetHeatingAdjustment::Radiator(radiator)).map(|v| v.value);
        let forecast = ctx.get(Temperature::RoomIn15Minutes(zone.room())).map(|v| v.value);
        let heating = ctx
            .get(radiator.current_heating_demand())
            .map(|v| v.value > Percent(0.0));
        let active = cycle_active(&target, current, forecast, adjustment.clone(), heating);
        tracing::debug!(
            %radiator, %target, %current, ?forecast, ?adjustment, ?heating, ?active,
            "Heating cycle for {radiator}: reported {heating:?}, requested {active:?}"
        );
        active
    }
}

fn cycle_active(
    target: &Range<DegreeCelsius>,
    current: DegreeCelsius,
    forecast: Option<DegreeCelsius>,
    adjustment: Option<AdjustmentDirection>,
    heating: Option<bool>,
) -> Option<bool> {
    if current >= *target.to()
        || adjustment == Some(AdjustmentDirection::MustOff)
        || forecast.is_some_and(|t| t >= *target.to())
    {
        return Some(false);
    }
    adjustment?;
    forecast?;
    if current <= *target.from() {
        return Some(true);
    }
    heating
}

#[cfg(test)]
mod tests {
    use super::*;
    use AdjustmentDirection::{Hold, MustOff};
    use DegreeCelsius as C;

    #[test]
    fn falling_forecast_never_starts_an_idle_radiator_inside_the_band() {
        let band = Range::new(C(20.0), C(21.0));
        for active in [false, true] {
            assert_eq!(
                cycle_active(&band, C(20.1), Some(C(19.8)), Some(Hold), Some(active)),
                Some(active)
            );
        }
        assert_eq!(cycle_active(&band, C(20.0), Some(C(19.8)), Some(Hold), Some(false)), Some(true));
    }

    #[test]
    fn predicted_overshoot_stops_an_active_cycle_and_blocks_a_cold_start() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(cycle_active(&band, C(20.6), Some(C(21.0)), Some(Hold), Some(true)), Some(false));
        assert_eq!(
            cycle_active(&band, C(19.9), Some(C(21.1)), Some(Hold), Some(false)),
            Some(false)
        );
    }

    #[test]
    fn actual_upper_bound_stops_even_when_forecast_is_missing() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(cycle_active(&band, C(21.0), None, None, Some(true)), Some(false));
    }

    #[test]
    fn cooldown_does_not_need_a_forecast_or_activity_report() {
        let band = Range::new(C(20.0), C(21.0));
        assert_eq!(cycle_active(&band, C(19.9), None, Some(MustOff), None), Some(false));
        assert_eq!(cycle_active(&band, C(19.9), None, Some(Hold), Some(false)), None);
        assert_eq!(cycle_active(&band, C(20.5), Some(C(20.6)), Some(Hold), None), None);
    }
}
