use r#macro::{EnumVariants, Id};

use crate::{
    core::{
        domain::Radiator,
        range::Range,
        unit::{DegreeCelsius, RateOfChange},
    },
    home_state::{
        HeatingActive, HeatingMode, HeatingSetPoint, TargetHeatingMode, Temperature, TemperatureChange,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
    t,
};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum ValveOpeningAdjustment {
    RadiatorTemperature(Radiator),
    RadiatorTemperatureIn15Minutes(Radiator),
    RoomTemperature(Radiator),
    RoomTemperatureIn15Minutes(Radiator),
    Combined(Radiator),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, derive_more::Display, serde::Serialize, serde::Deserialize)]
pub enum AdjustmentDirection {
    #[display("must increase")]
    MustIncrease = 2,
    #[display("should increase")]
    ShouldIncrease = 1,
    #[display("hold")]
    Hold = 0,
    #[display("should decrease")]
    ShouldDecrease = -1,
    #[display("must decrease")]
    MustDecrease = -2,
    #[display("must off")]
    MustOff = -3,
}

pub struct ValveOpeningAdjustmentStateProvider;

impl DerivedStateProvider<ValveOpeningAdjustment, AdjustmentDirection> for ValveOpeningAdjustmentStateProvider {
    fn calculate_current(
        &self,
        id: ValveOpeningAdjustment,
        ctx: &StateCalculationContext,
    ) -> Option<AdjustmentDirection> {
        use ValveOpeningAdjustment::*;
        let (radiator, forecast) = match id {
            RadiatorTemperature(r) | RoomTemperature(r) => (r, false),
            RadiatorTemperatureIn15Minutes(r) | RoomTemperatureIn15Minutes(r) => (r, true),
            Combined(r) => {
                // The surface forecast is diagnostic only. Only the room forecast influences control.
                let surface = ctx.get(RadiatorTemperature(r))?.value;
                let room = room_recommendation(
                    ctx.get(RoomTemperature(r))?.value,
                    ctx.get(RoomTemperatureIn15Minutes(r))?.value,
                );
                return Some(combine_adjustments(surface, room));
            }
        };
        let zone = radiator.heating_zone();
        let mode = ctx.get(TargetHeatingMode::from_radiator(radiator))?.value;
        if matches!(mode, HeatingMode::Off { .. }) {
            return Some(AdjustmentDirection::MustOff);
        }
        let heating = ctx.get(HeatingActive::Radiator(radiator))?.value;
        let room = ctx
            .get(if forecast {
                Temperature::RoomIn15Minutes(zone.room())
            } else {
                zone.room_temperature()
            })?
            .value;
        if matches!(id, RadiatorTemperature(_) | RadiatorTemperatureIn15Minutes(_)) {
            let surface = ctx
                .get(if forecast {
                    Temperature::RadiatorIn15Minutes(radiator)
                } else {
                    radiator.surface_temperature()
                })?
                .value;
            Some(radiator_adjustment(surface, room, &mode, heating))
        } else {
            // Assume the current rate still applies at the forecast temperature.
            let change = ctx.get(TemperatureChange::Room(zone.room()))?.value;
            let target = ctx.get(HeatingSetPoint::HeatingZone(zone))?.value;
            Some(room_adjustment(room, change, &target, &mode, heating))
        }
    }
}

fn radiator_adjustment(
    surface: DegreeCelsius,
    room: DegreeCelsius,
    mode: &HeatingMode,
    heating: bool,
) -> AdjustmentDirection {
    let allowed_rise = match mode {
        HeatingMode::Manual { .. } => 14.0,
        HeatingMode::Comfort => 11.0,
        HeatingMode::EnergySaving | HeatingMode::Sleep => 8.0,
        HeatingMode::Off { .. } | HeatingMode::Away => 6.0,
    };
    let limit = room + DegreeCelsius(allowed_rise);
    // The existing surface threshold uses one third of the absolute Celsius limit, not the rise.
    upper_limit_adjustment(surface, limit, limit / 3.0, DegreeCelsius(10.0), heating)
}

fn room_adjustment(
    room: DegreeCelsius,
    change: RateOfChange<DegreeCelsius>,
    target: &Range<DegreeCelsius>,
    mode: &HeatingMode,
    heating: bool,
) -> AdjustmentDirection {
    let min_rise_per_hour = match mode {
        HeatingMode::Manual { .. } | HeatingMode::Comfort => 0.75,
        HeatingMode::EnergySaving | HeatingMode::Sleep => 0.5,
        HeatingMode::Off { .. } | HeatingMode::Away => 0.2,
    };
    let limit = *target.to();
    if heating && room < limit && change < RateOfChange::new(DegreeCelsius(min_rise_per_hour), t!(1 hours)) {
        return AdjustmentDirection::MustIncrease;
    }
    upper_limit_adjustment(room, limit, (limit - *target.from()) / 3.0, DegreeCelsius(1.0), heating)
}

fn upper_limit_adjustment(
    temperature: DegreeCelsius,
    limit: DegreeCelsius,
    band: DegreeCelsius,
    overshoot: DegreeCelsius,
    heating: bool,
) -> AdjustmentDirection {
    use AdjustmentDirection::*;
    if temperature > limit + overshoot {
        MustOff
    } else if temperature > limit {
        MustDecrease
    } else if heating && temperature >= limit - band {
        ShouldDecrease
    } else {
        Hold
    }
}

fn room_recommendation(now: AdjustmentDirection, forecast: AdjustmentDirection) -> AdjustmentDirection {
    use AdjustmentDirection::*;
    // A forecast can suggest a step or cancel a soft request, never force a change.
    let suggestion = match forecast {
        MustOff | MustDecrease | ShouldDecrease => ShouldDecrease,
        MustIncrease | ShouldIncrease => ShouldIncrease,
        Hold => Hold,
    };
    match (now, suggestion) {
        (Hold, _) => suggestion,
        (ShouldIncrease, ShouldDecrease) | (ShouldDecrease, ShouldIncrease) => Hold,
        _ => now,
    }
}

fn combine_adjustments(radiator: AdjustmentDirection, room: AdjustmentDirection) -> AdjustmentDirection {
    use AdjustmentDirection::*;
    match (radiator, room) {
        (MustOff, _) | (_, MustOff) => MustOff,
        (_, MustIncrease) => MustIncrease,
        (MustDecrease, _) | (_, MustDecrease) => MustDecrease,
        (MustIncrease, _) | (_, Hold) => radiator,
        _ => room, // Room wins conflicting soft requests.
    }
}

#[test]
fn surface_cooldown_applies_even_when_idle_and_only_above_the_overshoot_limit() {
    use AdjustmentDirection::*;
    use DegreeCelsius as C;
    // Comfort allows 11 °C above room temperature plus 10 °C before cooldown.
    for (surface, active, expected) in [
        (21.0, false, Hold),
        (21.0, true, ShouldDecrease),
        (31.0, true, ShouldDecrease),
        (41.0, false, MustDecrease),
        (41.1, false, MustOff),
    ] {
        assert_eq!(
            radiator_adjustment(C(surface), C(20.0), &HeatingMode::Comfort, active),
            expected
        );
    }
}

#[test]
fn slow_warming_takes_priority_inside_the_upper_band_only_while_heating() {
    use AdjustmentDirection::*;
    use DegreeCelsius as C;
    let band = Range::new(C(19.6), C(20.0));
    for (room, rise, active, expected) in [
        (19.9, 0.5, false, Hold),
        (19.9, 0.5, true, MustIncrease),
        (19.9, 0.75, true, ShouldDecrease),
        (20.0, 0.5, true, ShouldDecrease),
    ] {
        let change = RateOfChange::new(C(rise), t!(1 hours));
        assert_eq!(room_adjustment(C(room), change, &band, &HeatingMode::Comfort, active), expected);
    }
}

#[test]
fn rise_at_hourly_threshold_does_not_force_an_increase() {
    let band = Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0));
    // 0.11 °C in 528 seconds is exactly the Comfort threshold of 0.75 °C/h.
    let change = RateOfChange::new(DegreeCelsius(0.11), t!(528 seconds));
    assert_eq!(
        room_adjustment(DegreeCelsius(19.9), change, &band, &HeatingMode::Comfort, true),
        AdjustmentDirection::ShouldDecrease
    );
}

#[test]
fn recommendation_priorities() {
    use AdjustmentDirection::{
        Hold, MustDecrease as Down, MustIncrease as Up, MustOff as Off, ShouldDecrease as Less, ShouldIncrease as More,
    };
    let directions = [Off, Down, Less, Hold, More, Up];
    // Rows: current room recommendation. Columns: forecast in the same order.
    let room = [
        [Off; 6],
        [Down; 6],
        [Less, Less, Less, Less, Hold, Hold],
        [Less, Less, Less, Hold, More, More],
        [Hold, Hold, Hold, More, More, More],
        [Up; 6],
    ];
    // Rows: radiator. Columns: room. Cooldown wins even over an urgent increase.
    let combined = [
        [Off; 6],
        [Off, Down, Down, Down, Down, Up],
        [Off, Down, Less, Less, More, Up],
        [Off, Down, Less, Hold, More, Up],
        [Off, Down, Less, More, More, Up],
        [Off, Down, Up, Up, Up, Up],
    ];
    for (i, a) in directions.iter().enumerate() {
        for (j, b) in directions.iter().enumerate() {
            assert_eq!(room_recommendation(*a, *b), room[i][j], "room {a}, forecast {b}");
            assert_eq!(combine_adjustments(*a, *b), combined[i][j], "radiator {a}, room {b}");
        }
    }
}
