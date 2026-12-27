use r#macro::{EnumVariants, Id};

use crate::{
    core::domain::{HeatingZone, Radiator},
    core::{range::Range, unit::DegreeCelsius},
};

use super::demand::{band, building_protection, comfort_demand, with_protection};
use crate::home_state::{
    ControlMode, HeatingControlMode,
    calc::{DerivedStateProvider, StateCalculationContext},
};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, EnumVariants, Id)]
pub enum HeatingSetPoint {
    Comfort(HeatingZone),
    BuildingProtection(HeatingZone),
    HeatingZone(HeatingZone),
    // Retain per-radiator target series for monitoring.
    Radiator(Radiator),
}

pub struct HeatingSetPointStateProvider;

impl DerivedStateProvider<HeatingSetPoint, Range<DegreeCelsius>> for HeatingSetPointStateProvider {
    fn calculate_current(&self, id: HeatingSetPoint, ctx: &StateCalculationContext) -> Option<Range<DegreeCelsius>> {
        match id {
            HeatingSetPoint::Comfort(zone) => Some(comfort_demand(zone, ctx)?.air.clone()),
            HeatingSetPoint::BuildingProtection(zone) => Some(building_protection(zone, ctx)),
            HeatingSetPoint::HeatingZone(zone) => match ctx.get(HeatingControlMode::HeatingZone(zone))?.value {
                ControlMode::Manual { temperature, .. } => Some(band(temperature.0 - 0.4, temperature.0)),
                // Off inhibits the controller, not the displayed automatic target.
                ControlMode::Auto | ControlMode::Off { .. } => Some(with_protection(
                    ctx.get(HeatingSetPoint::Comfort(zone))?.value,
                    ctx.get(HeatingSetPoint::BuildingProtection(zone))?.value,
                )),
            },
            HeatingSetPoint::Radiator(radiator) => ctx
                .get(HeatingSetPoint::HeatingZone(radiator.heating_zone()))
                .map(|dp| dp.value),
        }
    }
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, EnumVariants, Id)]
pub enum ThermostatSetPoint {
    Radiator(Radiator),
}

pub struct ThermostatSetPointStateProvider;

impl DerivedStateProvider<ThermostatSetPoint, Range<DegreeCelsius>> for ThermostatSetPointStateProvider {
    fn calculate_current(&self, id: ThermostatSetPoint, ctx: &StateCalculationContext) -> Option<Range<DegreeCelsius>> {
        use crate::device_state::HeatingSetPoint as DeviceSetPoint;
        let ThermostatSetPoint::Radiator(radiator) = id;
        let min_value = ctx.device_state(DeviceSetPoint::Lower(radiator)).map(|dp| dp.value.0);
        let max_value = ctx.device_state(DeviceSetPoint::Upper(radiator)).map(|dp| dp.value.0);
        match (min_value, max_value) {
            (Some(min), Some(max)) => Some(Range::new(DegreeCelsius(min), DegreeCelsius(max))),
            (Some(t), None) | (None, Some(t)) => Some(Range::new(DegreeCelsius(t), DegreeCelsius(t))),
            (None, None) => None,
        }
    }
}
