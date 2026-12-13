use crate::core::domain::Radiator;
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingSetPoint {
    Lower(Radiator),
    Upper(Radiator),
}
