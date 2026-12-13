use crate::{
    core::domain::{HeatingZone, Radiator},
    device_state::ThermostatHeating,
    home_state::calc::{DerivedStateProvider, StateCalculationContext},
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingActive {
    Radiator(Radiator),
    HeatingZone(HeatingZone),
}

pub struct HeatingActiveStateProvider;

impl DerivedStateProvider<HeatingActive, bool> for HeatingActiveStateProvider {
    fn calculate_current(&self, id: HeatingActive, ctx: &StateCalculationContext) -> Option<bool> {
        match id {
            HeatingActive::Radiator(radiator) => ctx
                .device_state(ThermostatHeating::Radiator(radiator))
                .map(|dp| dp.value),
            HeatingActive::HeatingZone(zone) => {
                zone_heating(zone, |radiator| ctx.get(HeatingActive::Radiator(radiator)).map(|dp| dp.value))
            }
        }
    }
}

fn zone_heating(zone: HeatingZone, active: impl Fn(Radiator) -> Option<bool>) -> Option<bool> {
    let mut all_reported = true;
    for radiator in zone.radiators() {
        match active(radiator) {
            Some(true) => return Some(true),
            None => all_reported = false,
            Some(false) => {}
        }
    }
    all_reported.then_some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn either_living_room_radiator_confirms_heat_but_both_must_confirm_idle() {
        let zone = HeatingZone::LivingRoom;
        for active in [Radiator::LivingRoomBig, Radiator::LivingRoomSmall] {
            assert_eq!(zone_heating(zone, |r| (r == active).then_some(true)), Some(true));
        }
        assert_eq!(zone_heating(zone, |r| (r == Radiator::LivingRoomBig).then_some(false)), None);
        assert_eq!(zone_heating(zone, |_| Some(false)), Some(false));
    }
}
