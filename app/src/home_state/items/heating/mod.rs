mod barely_warm_opening;
pub mod decision;
pub mod demand;
pub mod heating_active;
pub mod heating_set_point;
pub mod scenario;
pub mod valve_opening;

use std::{collections::HashMap, sync::OnceLock};

use crate::core::domain::{HeatingZone, Radiator};

pub use decision::{HeatingAction, HeatingReason, RadiatorAction, RadiatorReason};
pub use demand::{PanelWarmth, PanelWarmthDemand};
pub use heating_active::HeatingActive;
pub use heating_set_point::{HeatingSetPoint, ThermostatSetPoint};
pub use scenario::*;
pub use valve_opening::ValveOpening;

// The context owns these for one update. Only heating providers can access the
// results; other consumers read the independently timestamped home states.
pub(in crate::home_state) struct HeatingCalculations {
    comfort: HashMap<HeatingZone, OnceLock<Option<demand::HeatDemand>>>,
    decisions: HashMap<Radiator, OnceLock<Option<decision::RadiatorDecision>>>,
}

impl Default for HeatingCalculations {
    fn default() -> Self {
        Self {
            comfort: HeatingZone::variants()
                .iter()
                .map(|&zone| (zone, OnceLock::new()))
                .collect(),
            decisions: Radiator::variants()
                .iter()
                .map(|&radiator| (radiator, OnceLock::new()))
                .collect(),
        }
    }
}
