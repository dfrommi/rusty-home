use crate::core::domain::{ApartmentSide, RoomWithWindow};
use crate::home_state::calc::{DerivedStateProvider, StateCalculationContext};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, EnumVariants, Id)]
pub enum Opened {
    Room(RoomWithWindow),
    Side(ApartmentSide),
}

pub struct OpenedStateProvider;

impl DerivedStateProvider<Opened, bool> for OpenedStateProvider {
    fn calculate_current(&self, id: Opened, ctx: &StateCalculationContext) -> Option<bool> {
        use crate::device_state::Opened as DeviceOpened;

        match id {
            // Preserve the existing room behavior with partially available contacts.
            Opened::Room(room) => DeviceOpened::variants()
                .iter()
                .filter(|contact| contact.room() == room)
                .filter_map(|&contact| ctx.device_state(contact).map(|dp| dp.value))
                .reduce(|a, b| a || b),
            Opened::Side(side) => any_open(
                DeviceOpened::variants()
                    .iter()
                    .filter(|contact| contact.room().side() == side)
                    .map(|&contact| ctx.device_state(contact).map(|dp| dp.value)),
            ),
        }
    }
}

// One open contact proves an open side. A closed side requires all its contacts.
fn any_open(values: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let mut result = Some(false);
    for value in values {
        match value {
            Some(true) => return Some(true),
            None => result = None,
            Some(false) => (),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_side_needs_one_open_contact_but_closed_needs_all_closed() {
        assert_eq!(any_open([None, Some(true)]), Some(true));
        assert_eq!(any_open([Some(false), None]), None);
        assert_eq!(any_open([Some(false), Some(false)]), Some(false));
    }
}
