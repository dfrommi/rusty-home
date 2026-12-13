use r#macro::StateEnumDerive;

use crate::core::{time::DateTime, unit::*};

mod allergen_index;
mod completion_time;
mod current_power_usage;
mod effective_valve_opening;
mod energy_saving;
mod fan_activity;
mod heating_set_point;
mod is_running;
mod light_level;
mod opened;
mod particulate_matter;
mod power_available;
mod presence;
mod relative_humidity;
mod temperature;
mod thermostat_heating;
mod thermostat_in_heat_mode;
mod total_energy_consumption;
mod total_radiator_consumption;
mod valve_opening_limit;

pub use allergen_index::AllergenIndex;
pub use completion_time::CompletionTime;
pub use current_power_usage::CurrentPowerUsage;
pub use effective_valve_opening::EffectiveValveOpening;
pub use energy_saving::EnergySaving;
pub use fan_activity::FanActivity;
pub use heating_set_point::HeatingSetPoint;
pub use is_running::IsRunning;
pub use light_level::LightLevel;
pub use opened::Opened;
pub use particulate_matter::ParticulateMatter;
pub use power_available::PowerAvailable;
pub use presence::Presence;
pub use relative_humidity::RelativeHumidity;
pub use temperature::Temperature;
pub use thermostat_heating::ThermostatHeating;
pub use thermostat_in_heat_mode::ThermostatInHeatMode;
pub use total_energy_consumption::TotalEnergyConsumption;
pub use total_radiator_consumption::TotalRadiatorConsumption;
pub use valve_opening_limit::ValveOpeningLimit;

#[derive(Debug, Clone, PartialEq, StateEnumDerive)]
pub enum DeviceStateValue {
    AllergenIndex(allergen_index::AllergenIndex, AllergenIndexValue),
    CompletionTime(completion_time::CompletionTime, DateTime),
    EnergySaving(energy_saving::EnergySaving, bool),
    CurrentPowerUsage(current_power_usage::CurrentPowerUsage, Watt),
    FanActivity(fan_activity::FanActivity, FanAirflow),
    EffectiveValveOpening(effective_valve_opening::EffectiveValveOpening, Percent),
    ValveOpeningLimit(valve_opening_limit::ValveOpeningLimit, Percent),
    ThermostatHeating(thermostat_heating::ThermostatHeating, bool),
    ThermostatInHeatMode(thermostat_in_heat_mode::ThermostatInHeatMode, bool),
    IsRunning(is_running::IsRunning, bool),
    LightLevel(light_level::LightLevel, Lux),
    Opened(opened::Opened, bool),
    ParticulateMatter(particulate_matter::ParticulateMatter, MicrogramsPerCubicMeter),
    PowerAvailable(power_available::PowerAvailable, bool),
    Presence(presence::Presence, bool),
    RelativeHumidity(relative_humidity::RelativeHumidity, Percent),
    HeatingSetPoint(heating_set_point::HeatingSetPoint, DegreeCelsius),
    Temperature(temperature::Temperature, DegreeCelsius),
    TotalEnergyConsumption(total_energy_consumption::TotalEnergyConsumption, KiloWattHours),
    TotalRadiatorConsumption(total_radiator_consumption::TotalRadiatorConsumption, HeatingUnit),
}

impl DeviceStateValue {
    /// Returns the typed minimum change for this incoming value, if this state opts into filtering.
    pub fn minimum_storage_delta(&self) -> Option<f64> {
        match self {
            DeviceStateValue::CurrentPowerUsage(id, value) => id.minimum_storage_delta(*value).as_ref().map(f64::from),
            DeviceStateValue::LightLevel(id, value) => id.minimum_storage_delta(*value).as_ref().map(f64::from),
            DeviceStateValue::CompletionTime(id, value) => {
                //DateTime is stored as millis in DB. Breaks encapsuliation a bit
                id.minimum_storage_delta(*value).as_ref().map(|d| d.as_millis() as f64)
            }
            _ => None,
        }
    }
}

impl From<&DeviceStateValue> for f64 {
    fn from(value: &DeviceStateValue) -> Self {
        match value {
            DeviceStateValue::AllergenIndex(_, v) => v.into(),
            DeviceStateValue::CurrentPowerUsage(_, v) => v.into(),
            DeviceStateValue::FanActivity(_, v) => v.into(),
            DeviceStateValue::EffectiveValveOpening(_, v) => v.into(),
            DeviceStateValue::ValveOpeningLimit(_, v) => v.into(),
            DeviceStateValue::LightLevel(_, v) => v.into(),
            DeviceStateValue::ParticulateMatter(_, v) => v.into(),
            DeviceStateValue::RelativeHumidity(_, v) => v.into(),
            DeviceStateValue::HeatingSetPoint(_, v) => v.into(),
            DeviceStateValue::Temperature(_, v) => v.into(),
            DeviceStateValue::TotalEnergyConsumption(_, v) => v.into(),
            DeviceStateValue::TotalRadiatorConsumption(_, v) => v.into(),
            DeviceStateValue::CompletionTime(_, v) => v.unix_millis() as f64,
            DeviceStateValue::EnergySaving(_, v)
            | DeviceStateValue::ThermostatHeating(_, v)
            | DeviceStateValue::ThermostatInHeatMode(_, v)
            | DeviceStateValue::IsRunning(_, v)
            | DeviceStateValue::Opened(_, v)
            | DeviceStateValue::PowerAvailable(_, v)
            | DeviceStateValue::Presence(_, v) => {
                if *v {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}
