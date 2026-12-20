use r#macro::{EnumVariants, Id};

use crate::{
    core::domain::{HeatingZone, Radiator},
    core::{range::Range, unit::DegreeCelsius},
};

use crate::home_state::{
    HeatingMode, TargetHeatingMode,
    calc::{DerivedStateProvider, StateCalculationContext},
};

use crate::t;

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
                    HeatingMode::Off { .. } => super::target_heating_mode::automatic_mode(id, ctx)?,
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

fn setpoint_for_mode(zone: HeatingZone, mode: &HeatingMode) -> Option<Range<DegreeCelsius>> {
    use HeatingMode::*;
    use HeatingZone::*;

    //TODO make more elaborate, detect need for heat better
    let now = t!(now);
    let is_warmish_outside = (3..=9).contains(&now.month()) && (now.time().is_between(t!(7:00), t!(21:00)));

    let t = match (zone, mode) {
        (_, Off { .. }) => return None,
        (_, Manual { temperature: t, .. }) => t.0,

        (_, _) if is_warmish_outside => 15.0,
        (LivingRoom, Away) => 17.0,
        (LivingRoom, Sleep) => 18.5,
        (LivingRoom, EnergySaving) => 19.0,
        (LivingRoom, Comfort) => 20.0,
        (RoomOfRequirements, Away) => 16.0,
        (RoomOfRequirements, Sleep) => 17.0,
        (RoomOfRequirements, EnergySaving) => 18.0,
        (RoomOfRequirements, Comfort) => 19.0,
        (Bedroom, Away) => 16.5,
        (Bedroom, Sleep) => 18.0,
        (Bedroom, EnergySaving) => 17.5,
        (Bedroom, Comfort) => 19.0,
        (Kitchen, Away) => 16.0,
        (Kitchen, Sleep) => 16.5,
        (Kitchen, EnergySaving) => 17.0,
        (Kitchen, Comfort) => 18.0,
        (Bathroom, _) => 15.0,
    };

    //range: 0.2 - 1.0 with 0.2 increments
    let offset = match (zone, mode) {
        (_, Off { .. }) => return None,
        (Bedroom, Sleep) => 0.8,
        (_, Comfort) | (_, Manual { .. }) => 0.4,
        (_, EnergySaving) | (_, Sleep) | (_, Away) => 1.0,
    };

    Some(Range::new(DegreeCelsius(t), DegreeCelsius(t - offset)))
}
