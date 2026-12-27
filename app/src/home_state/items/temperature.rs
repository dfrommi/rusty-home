use r#macro::{EnumVariants, Id};

use crate::core::domain::{Radiator, Room};
use crate::core::math::round_to_one_decimal;
use crate::core::time::DateTime;
use crate::core::timeseries::DataFrame;
use crate::core::unit::{DegreeCelsius, Meter};
use crate::home_state::TemperatureChange;
use crate::home_state::calc::{DerivedStateProvider, StateCalculationContext};
use crate::t;

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum Temperature {
    Outside,
    Room(Room),
    Radiator(Radiator),
    ThermostatExternal(Radiator),
    RadiatorPipe(Radiator),
    StoredWall(Room),
    RoomIn15Minutes(Room),
    BedroomCorner,
}

// Stable December IR readings (corner/room/outside: 14.3/16.66/6 and
// 14.5/17.27/5) suggest f_Rsi ≈ 0.78. Use this vulnerable surface as a
// common reference for stored heat, not as a measured factor for every room.
const WALL_F_RSI: f64 = 0.78;
// Provisional: the corner barely cooled during ventilation. The observations
// do not identify the time constant or the fraction that responds quickly.
const WALL_TAU_HOURS: f64 = 8.0;
const CORNER_STORED_SHARE: f64 = 0.6;

pub struct TemperatureStateProvider;

impl DerivedStateProvider<Temperature, DegreeCelsius> for TemperatureStateProvider {
    fn calculate_current(&self, id: Temperature, ctx: &StateCalculationContext) -> Option<DegreeCelsius> {
        use crate::device_state::Temperature as DeviceTemperature;

        match id {
            Temperature::Outside => ctx.device_state(DeviceTemperature::Outside)?.value,
            Temperature::Room(room) => match room {
                Room::LivingRoom => ctx.device_state(DeviceTemperature::LivingRoomTado)?.value,
                Room::RoomOfRequirements => ctx.device_state(DeviceTemperature::RoomOfRequirementsTado)?.value,
                //estimate temperature in the middle of the bed
                Room::Bedroom => calculate_weighted_temperature(&[
                    (ctx.device_state(DeviceTemperature::BedroomTado)?.value, Meter(2.4)),
                    (ctx.device_state(DeviceTemperature::Bedroom)?.value, Meter(0.8)),
                ])?,
                Room::Kitchen => ctx.device_state(DeviceTemperature::Kitchen)?.value,
                Room::Bathroom => {
                    let shower = ctx.device_state(DeviceTemperature::BathroomShower);
                    let dehumidifier = ctx.device_state(DeviceTemperature::Dehumidifier);

                    match (shower, dehumidifier) {
                        (Some(shower), Some(dehumidifier)) => {
                            DegreeCelsius((shower.value.0 + dehumidifier.value.0) / 2.0)
                        }
                        (Some(shower), None) => shower.value,
                        (None, Some(dehumidifier)) => dehumidifier.value,
                        (None, None) => return None,
                    }
                }
            },
            Temperature::Radiator(thermostat) => ctx.device_state(DeviceTemperature::Radiator(thermostat))?.value,
            Temperature::ThermostatExternal(radiator) => {
                ctx.device_state(DeviceTemperature::ThermostatExternal(radiator))?.value
            }
            Temperature::RadiatorPipe(radiator) => ctx.device_state(DeviceTemperature::RadiatorPipe(radiator))?.value,
            Temperature::StoredWall(room) => {
                // all_since alone can return retained data when current inputs are missing.
                ctx.get(Temperature::Room(room))?;
                ctx.get(Temperature::Outside)?;
                let now = t!(now);
                let since = now - t!(24 hours); // Three time constants within the 25 h retention.
                let indoor = lagged_temperature(&ctx.all_since(Temperature::Room(room), since)?, now)?;
                let outside = lagged_temperature(&ctx.all_since(Temperature::Outside, since)?, now)?;
                ctx.trace(id, "lagged_room", indoor);
                ctx.trace(id, "lagged_outside", outside);
                ctx.trace(id, "tau_hours", WALL_TAU_HOURS);
                ctx.trace(id, "f_rsi", WALL_F_RSI);
                // Avoid persisting a change on every tick as the wall approaches equilibrium.
                round_to_one_decimal(equilibrium(indoor, outside))
            }
            Temperature::RoomIn15Minutes(room) => {
                let current = ctx.get(Temperature::Room(room))?.value;
                let change = ctx.get(TemperatureChange::Room(room))?.value;
                current + change.per(t!(15 minutes))
            }
            Temperature::BedroomCorner => {
                let room = ctx.get(Temperature::Room(Room::Bedroom))?.value;
                let outside = ctx.get(Temperature::Outside)?.value;
                let stored = ctx.get(Temperature::StoredWall(Room::Bedroom))?.value;
                ctx.trace(id, "t_room", room);
                ctx.trace(id, "t_outside", outside);
                ctx.trace(id, "stored_wall", stored);
                ctx.trace(id, "stored_share", CORNER_STORED_SHARE);
                ctx.trace(id, "f_rsi", WALL_F_RSI);
                corner_temperature(room, outside, stored)
            }
        }
        .into()
    }
}

fn equilibrium(room: DegreeCelsius, outside: DegreeCelsius) -> DegreeCelsius {
    outside + WALL_F_RSI * (room - outside)
}

fn corner_temperature(room: DegreeCelsius, outside: DegreeCelsius, stored: DegreeCelsius) -> DegreeCelsius {
    let target = equilibrium(room, outside);
    target + CORNER_STORED_SHARE * (stored - target)
}

// A first-order wall responds to each recorded step by 1 - exp(-age/tau).
// Seed with the oldest available value (the boundary predecessor if present).
// A single startup reading therefore implies equilibrium, not zero degrees.
fn lagged_temperature(history: &DataFrame<DegreeCelsius>, now: DateTime) -> Option<DegreeCelsius> {
    let mut readings = history.iter();
    let mut previous = readings.next()?.value;
    let mut estimate = previous;
    for reading in readings {
        let age_hours = now.elapsed_since(reading.timestamp).as_hours_f64();
        estimate = estimate + (reading.value - previous) * (1.0 - (-age_hours / WALL_TAU_HOURS).exp());
        previous = reading.value;
    }
    Some(estimate)
}

//TODO make more generic for any value with distance weighting
fn calculate_weighted_temperature(sensors: &[(DegreeCelsius, Meter)]) -> Option<DegreeCelsius> {
    let mut weighted_sum = 0.0;
    let mut total_weight = 0.0;

    for (temperature, distance) in sensors {
        if !distance.0.is_finite() || distance.0 <= 0.0 {
            return None;
        }

        let weight = 1.0 / distance.0;
        weighted_sum += temperature.0 * weight;
        total_weight += weight;
    }

    (total_weight > 0.0).then_some(DegreeCelsius(weighted_sum / total_weight))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_corner_matches_ir_readings_and_changes_little_during_ventilation() {
        for (room, outside, measured, aired_room, aired_outside) in
            [(16.66, 6.0, 14.3, 16.57, 5.0), (17.27, 5.0, 14.5, 16.635, 4.0)]
        {
            let stored = equilibrium(DegreeCelsius(room), DegreeCelsius(outside));
            assert!((stored.0 - measured).abs() < 0.1);
            let aired = corner_temperature(DegreeCelsius(aired_room), DegreeCelsius(aired_outside), stored);
            assert!((aired.0 - measured).abs() < 0.3);
        }
    }

    #[test]
    fn prolonged_frost_leaves_a_colder_corner_after_weather_recovers() -> anyhow::Result<()> {
        use crate::core::timeseries::DataPoint;

        let now = t!(now);
        let room = DegreeCelsius(18.0);
        let mild = DegreeCelsius(6.0);
        let weather = DataFrame::new([DataPoint::new(mild, now - t!(24 hours))]);
        assert_eq!(lagged_temperature(&weather, now), Some(mild));
        let recovered = |hours| -> anyhow::Result<DegreeCelsius> {
            let mut history = weather.clone();
            history.insert(DataPoint::new(
                DegreeCelsius(-5.0),
                now - crate::core::time::Duration::hours(hours),
            ));
            history.insert(DataPoint::new(mild, now));
            let stored = equilibrium(
                room,
                lagged_temperature(&history, now).ok_or_else(|| anyhow::anyhow!("missing weather"))?,
            );
            Ok(corner_temperature(room, mild, stored))
        };
        assert!(recovered(18)?.0 < recovered(1)?.0 - 0.8);
        Ok(())
    }

    #[test]
    fn calculates_inverse_distance_weighted_temperature() {
        let Some(temperature) = calculate_weighted_temperature(&[
            (DegreeCelsius(17.34), Meter(1.0)),
            (DegreeCelsius(16.64), Meter(1.5)),
            (DegreeCelsius(17.91), Meter(2.0)),
        ]) else {
            panic!("valid distances must produce a temperature");
        };

        assert!((temperature.0 - 17.256_153_846_153_85).abs() < 1e-12);
    }

    #[test]
    fn accepts_any_number_of_sensors() {
        let Some(temperature) = calculate_weighted_temperature(&[
            (DegreeCelsius(10.0), Meter(1.0)),
            (DegreeCelsius(20.0), Meter(2.0)),
            (DegreeCelsius(30.0), Meter(4.0)),
            (DegreeCelsius(40.0), Meter(8.0)),
        ]) else {
            panic!("valid distances must produce a temperature");
        };

        assert!((temperature.0 - 17.333_333_333_333_332).abs() < 1e-12);
    }

    #[test]
    fn rejects_empty_or_invalid_sensor_distances() {
        assert_eq!(calculate_weighted_temperature(&[]), None);
        assert_eq!(calculate_weighted_temperature(&[(DegreeCelsius(20.0), Meter(0.0))]), None);
        assert_eq!(calculate_weighted_temperature(&[(DegreeCelsius(20.0), Meter(-1.0))]), None);
    }
}
