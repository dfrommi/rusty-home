use crate::core::domain::Radiator;
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum Temperature {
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
    ThermostatInternal(Radiator),
    ThermostatExternal(Radiator),
}
