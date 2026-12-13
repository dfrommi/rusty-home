use crate::core::{
    domain::Radiator,
    range::Range,
    time::DateTime,
    unit::{DegreeCelsius, Percent},
};

#[derive(Debug, Clone)]
pub struct ThermostatReport {
    pub radiator: Radiator,
    pub device_id: String,
    pub last_seen: DateTime,
    pub system_mode: Option<String>,
    pub running_state: Option<String>,

    pub heating_valve_position: Option<f64>,
    pub occupied_heating_setpoint: f64,
    pub temperature_accuracy: f64,
    pub local_temperature: f64,
    pub external_temperature_input: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ThermostatTarget {
    Off,
    Heat {
        target_temperature: Range<DegreeCelsius>,
        demand: Percent,
    },
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ThermostatUpdate {
    AlreadyReflected,
    Sent,
}
