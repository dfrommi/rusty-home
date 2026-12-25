use r#macro::StateEnumDerive;

use crate::core::{
    time::{DateTime, Duration},
    unit::*,
};

mod allergen_index;
mod completion_time;
mod current_power_usage;
mod effective_valve_opening;
mod energy_saving;
mod fan_activity;
mod heating_set_point;
mod is_running;
mod last_button_press;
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
pub use last_button_press::LastButtonPress;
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
#[state_serde]
pub enum DeviceStateValue {
    AllergenIndex(allergen_index::AllergenIndex, AllergenIndexValue),
    CompletionTime(completion_time::CompletionTime, DateTime),
    EnergySaving(energy_saving::EnergySaving, bool),
    CurrentPowerUsage(current_power_usage::CurrentPowerUsage, Watt),
    FanActivity(fan_activity::FanActivity, FanSpeed),
    EffectiveValveOpening(effective_valve_opening::EffectiveValveOpening, Percent),
    ValveOpeningLimit(valve_opening_limit::ValveOpeningLimit, Percent),
    ThermostatHeating(thermostat_heating::ThermostatHeating, bool),
    ThermostatInHeatMode(thermostat_in_heat_mode::ThermostatInHeatMode, bool),
    IsRunning(is_running::IsRunning, bool),
    LastButtonPress(last_button_press::LastButtonPress, DateTime),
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
    pub fn is_duplicate_of(&self, current: &Self) -> bool {
        if self == current {
            return true;
        }

        match (self, current) {
            (Self::CurrentPowerUsage(id, new), Self::CurrentPowerUsage(old_id, old)) if id == old_id => id
                .minimum_storage_delta(*new)
                .is_some_and(|delta| Watt((new.0 - old.0).abs()) < delta),
            (Self::LightLevel(id, new), Self::LightLevel(old_id, old)) if id == old_id => id
                .minimum_storage_delta(*new)
                .is_some_and(|delta| delta.0 > 0 && new.0.abs_diff(old.0) < delta.0.cast_unsigned()),
            (Self::CompletionTime(id, new), Self::CompletionTime(old_id, old)) if id == old_id => {
                // Keep the historical millisecond threshold for completion-time updates.
                let change = Duration::millis((new.unix_millis() - old.unix_millis()).abs());
                change == Duration::zero() || id.minimum_storage_delta(*new).is_some_and(|delta| change < delta)
            }
            _ => false,
        }
    }
}
