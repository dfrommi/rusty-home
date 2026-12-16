use crate::core::domain::{ApartmentSide, RoomWithWindow};
use crate::core::timeseries::DataPoint;
use crate::home_state::calc::{DerivedStateProvider, StateCalculationContext};
use crate::t;
use r#macro::{EnumVariants, Id};

use super::Opened;

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum Ventilation {
    Room(RoomWithWindow),
    AcrossAllRooms,
    CrossVentilation,
}

pub struct VentilationStateProvider;

impl DerivedStateProvider<Ventilation, bool> for VentilationStateProvider {
    fn calculate_current(&self, id: Ventilation, ctx: &StateCalculationContext) -> Option<bool> {
        match id {
            Ventilation::Room(room) => {
                let window_opened = ctx.get(Opened::Room(room))?;
                Some(window_opened.value && window_opened.timestamp.elapsed() >= t!(20 seconds))
            }
            Ventilation::CrossVentilation => cross_ventilation(
                ctx.get(Opened::Side(ApartmentSide::North)),
                ctx.get(Opened::Side(ApartmentSide::South)),
            ),
            Ventilation::AcrossAllRooms => {
                for room in RoomWithWindow::variants().iter() {
                    let window_opened = ctx.get(Opened::Room(*room))?;
                    if !window_opened.value {
                        return Some(false);
                    }
                }
                Some(true)
            }
        }
    }
}

fn cross_ventilation(north: Option<DataPoint<bool>>, south: Option<DataPoint<bool>>) -> Option<bool> {
    if north.as_ref().is_some_and(|dp| !dp.value) || south.as_ref().is_some_and(|dp| !dp.value) {
        return Some(false);
    }
    let since = north?.timestamp.max(south?.timestamp);
    Some(since.elapsed() >= t!(30 seconds))
}
