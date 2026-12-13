pub mod heating_active;
pub mod heating_permitted;
pub mod heating_required;
pub mod heating_set_point;
pub mod target_heating_mode;
mod target_valve_opening;
pub mod valve_opening;
pub mod valve_opening_adjustment;

pub use heating_active::HeatingActive;
pub use heating_permitted::HeatingPermitted;
pub use heating_required::HeatingRequired;
pub use heating_set_point::{HeatingSetPoint, ThermostatSetPoint};
pub use target_heating_mode::*;
pub use valve_opening::ValveOpening;
pub use valve_opening_adjustment::{AdjustmentDirection, ValveOpeningAdjustment};

use crate::{
    core::domain::{HeatingZone, Radiator},
    core::{
        range::Range,
        unit::{DegreeCelsius, Percent, RateOfChange},
    },
    t,
};

struct HeatingAdjustmentStrategy {
    max: DegreeCelsius,
    min_heatup: Option<RateOfChange<DegreeCelsius>>,
    band: DegreeCelsius,
    max_overshoot: DegreeCelsius,
}

impl HeatingAdjustmentStrategy {
    fn new(
        range: (DegreeCelsius, DegreeCelsius),
        min_heatup: Option<RateOfChange<DegreeCelsius>>,
        max_overshoot: DegreeCelsius,
    ) -> Self {
        Self {
            max: range.1,
            band: (range.1 - range.0) * 1.0 / 3.0,
            min_heatup,
            max_overshoot,
        }
    }
}

struct ControlLimits {
    step: Percent,

    min_output: Percent,
    max_output: Percent,
}

impl ControlLimits {
    fn new(radiator: &Radiator, mode: &HeatingMode) -> Self {
        let (min_output, step) = match radiator {
            Radiator::LivingRoomBig | Radiator::LivingRoomSmall | Radiator::RoomOfRequirements => {
                (Percent(12.0), Percent(5.0))
            }
            Radiator::Bedroom | Radiator::Kitchen => (Percent(6.0), Percent(3.0)),
            Radiator::Bathroom => (Percent(10.0), Percent(7.0)),
        };

        let max_output = match mode {
            HeatingMode::EnergySaving => Percent(40.0),
            HeatingMode::Comfort => Percent(50.0),
            HeatingMode::Manual(_, _) => Percent(60.0),
            HeatingMode::Sleep => Percent(40.0),
            HeatingMode::Away => Percent(30.0),
            HeatingMode::Off(_) => Percent(0.0),
        };
        Self {
            step,
            min_output: min_output.min(max_output),
            max_output,
        }
    }

    fn clamp(&self, output: Percent) -> Percent {
        let output = output.round();
        if output < self.min_output {
            self.min_output
        } else if output > self.max_output {
            self.max_output
        } else {
            output
        }
        .clamp()
    }
}

fn radiator_strategy(current_room_temperature: DegreeCelsius, mode: HeatingMode) -> HeatingAdjustmentStrategy {
    let max_temp = match mode {
        HeatingMode::Manual(_, _) => 14.0,
        HeatingMode::Comfort => 11.0,
        HeatingMode::EnergySaving => 8.0,
        HeatingMode::Sleep => 8.0,

        HeatingMode::Off(_) | HeatingMode::Away => 6.0,
    };

    HeatingAdjustmentStrategy::new(
        (
            DegreeCelsius(0.0), //no forced heating caused by radiator temp
            current_room_temperature + DegreeCelsius(max_temp),
        ),
        None,
        //don't force it off due to radiator unless very hot
        DegreeCelsius(10.0),
    )
}

fn setpoint_strategy(setpoint: Range<DegreeCelsius>, mode: HeatingMode) -> HeatingAdjustmentStrategy {
    let min_heatup_per_hour = match mode {
        HeatingMode::Manual(_, _) | HeatingMode::Comfort => 0.75,
        HeatingMode::EnergySaving | HeatingMode::Sleep => 0.5,

        HeatingMode::Off(_) | HeatingMode::Away => 0.2,
    };

    HeatingAdjustmentStrategy::new(
        setpoint.into(),
        RateOfChange::new(DegreeCelsius(min_heatup_per_hour), t!(1 hours)).into(),
        DegreeCelsius(1.0),
    )
}

fn setpoint_for_mode(zone: HeatingZone, mode: &HeatingMode) -> Option<Range<DegreeCelsius>> {
    use HeatingMode::*;
    use HeatingZone::*;

    //TODO make more elaborate, detect need for heat better
    let now = t!(now);
    let is_warmish_outside = (3..=9).contains(&now.month()) && (now.time().is_between(t!(7:00), t!(21:00)));

    let t = match (zone, mode) {
        (_, Off(_)) => return None,
        (_, Manual(t, _)) => t.0,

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
        (_, Off(_)) => return None,
        (Bedroom, Sleep) => 0.8,
        (_, Comfort) | (_, Manual(_, _)) => 0.4,
        (_, EnergySaving) | (_, Sleep) | (_, Away) => 1.0,
    };

    Some(Range::new(DegreeCelsius(t), DegreeCelsius(t - offset)))
}
