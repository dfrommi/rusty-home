use r#macro::{EnumVariants, Id};

use crate::{
    core::domain::{HeatingZone, Radiator},
    core::{range::Range, unit::DegreeCelsius},
};

use crate::home_state::{
    HeatingMode, TargetHeatingMode,
    calc::{DerivedStateProvider, StateCalculationContext},
};

use super::setpoint_for_mode;

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, EnumVariants, Id)]
pub enum HeatingSetPoint {
    HeatingZone(HeatingZone),
    // Retain per-radiator target series for monitoring.
    Radiator(Radiator),
}

pub struct HeatingSetPointStateProvider;

impl DerivedStateProvider<HeatingSetPoint, Range<DegreeCelsius>> for HeatingSetPointStateProvider {
    fn calculate_current(&self, id: HeatingSetPoint, ctx: &StateCalculationContext) -> Option<Range<DegreeCelsius>> {
        match id {
            HeatingSetPoint::HeatingZone(zone) => {
                let id = TargetHeatingMode::HeatingZone(zone);
                let mode = match ctx.get(id)?.value {
                    HeatingMode::Off(_) => super::target_heating_mode::automatic_mode(id, ctx)?,
                    mode => mode,
                };
                setpoint_for_mode(zone, &mode)
            }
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
