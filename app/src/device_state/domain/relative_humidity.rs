use r#macro::{EnumVariants, Id};

use crate::core::domain::Radiator;

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum RelativeHumidity {
    Outside,
    LivingRoom,
    RoomOfRequirements,
    Bedroom,
    BedroomAirPurifier,
    BedroomDehumidifier,
    BedroomOuterWall,
    Kitchen,
    KitchenOuterWall,
    BathroomShower,
    Dehumidifier,
    LivingRoomTado,
    RoomOfRequirementsTado,
    BedroomTado,
    Radiator(Radiator),
    RadiatorPipe(Radiator),
}
