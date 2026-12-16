use crate::core::domain::RoomWithWindow;
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, EnumVariants, Id)]
pub enum Opened {
    KitchenWindow,
    BedroomWindow,
    LivingRoomWindowLeft,
    LivingRoomWindowRight,
    LivingRoomWindowSide,
    LivingRoomBalconyDoor,
    RoomOfRequirementsWindowLeft,
    RoomOfRequirementsWindowRight,
    RoomOfRequirementsWindowSide,
}

impl Opened {
    pub fn room(self) -> RoomWithWindow {
        match self {
            Self::BedroomWindow => RoomWithWindow::Bedroom,
            Self::KitchenWindow => RoomWithWindow::Kitchen,
            Self::LivingRoomWindowLeft
            | Self::LivingRoomWindowRight
            | Self::LivingRoomWindowSide
            | Self::LivingRoomBalconyDoor => RoomWithWindow::LivingRoom,
            Self::RoomOfRequirementsWindowLeft
            | Self::RoomOfRequirementsWindowRight
            | Self::RoomOfRequirementsWindowSide => RoomWithWindow::RoomOfRequirements,
        }
    }
}
