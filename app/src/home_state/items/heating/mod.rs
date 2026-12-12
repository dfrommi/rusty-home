pub mod heating_demand;
pub mod heating_demand_limit;
pub mod heating_enabled;
pub mod heating_permitted;
pub mod heating_required;
pub mod set_point;
pub mod target_heating_adjustment;
pub mod target_heating_demand;
pub mod target_heating_mode;

pub use heating_demand::HeatingDemand;
pub use heating_demand_limit::HeatingDemandLimit;
pub use heating_enabled::HeatingEnabled;
pub use heating_permitted::HeatingPermitted;
pub use heating_required::HeatingRequired;
pub use set_point::SetPoint;
pub use target_heating_adjustment::{AdjustmentDirection, TargetHeatingAdjustment};
pub use target_heating_demand::TargetHeatingDemand;
pub use target_heating_mode::*;

use crate::{
    core::domain::Radiator,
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

        Self {
            step,
            min_output,
            max_output: match mode {
                HeatingMode::EnergySaving => Percent(40.0),
                HeatingMode::Comfort => Percent(50.0),
                HeatingMode::Manual(_, _) => Percent(60.0),
                HeatingMode::Sleep => Percent(40.0),
                HeatingMode::Away => Percent(30.0),
            }
            .max(min_output),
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

        HeatingMode::Away => 6.0,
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

        HeatingMode::Away => 0.2,
    };

    HeatingAdjustmentStrategy::new(
        setpoint.into(),
        RateOfChange::new(DegreeCelsius(min_heatup_per_hour), t!(1 hours)).into(),
        DegreeCelsius(1.0),
    )
}

fn setpoint_for_mode(radiator: Radiator, mode: &HeatingMode) -> Range<DegreeCelsius> {
    use HeatingMode::*;
    use Radiator::*;

    //TODO make more elaborate, detect need for heat better
    let now = t!(now);
    let is_warmish_outside = (3..=9).contains(&now.month()) && (now.time().is_between(t!(7:00), t!(21:00)));

    let t = match (radiator, mode) {
        (_, Manual(t, _)) => t.0,

        (_, _) if is_warmish_outside => 15.0,
        (LivingRoomBig, Away) | (LivingRoomSmall, Away) => 17.0,
        (LivingRoomBig, Sleep) | (LivingRoomSmall, Sleep) => 18.5,
        (LivingRoomBig, EnergySaving) | (LivingRoomSmall, EnergySaving) => 19.0,
        (LivingRoomBig, Comfort) | (LivingRoomSmall, Comfort) => 20.0,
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
    let offset = match (radiator, mode) {
        (Bedroom, Sleep) => 0.8,
        (_, Comfort) | (_, Manual(_, _)) => 0.4,
        (_, EnergySaving) | (_, Sleep) | (_, Away) => 1.0,
    };

    Range::new(DegreeCelsius(t), DegreeCelsius(t - offset))
}
