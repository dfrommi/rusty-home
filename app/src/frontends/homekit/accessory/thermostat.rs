use super::{Accessory, HomekitCommand};
use crate::home_state::{HeatingDemand, HeatingMode, HomeStateValue, SetPoint, TargetHeatingMode, Temperature};
use crate::trigger::{HeatingRequest, UserTrigger};
use crate::{
    core::domain::{HeatingZone, Radiator},
    core::unit::DegreeCelsius,
    frontends::homekit::{HomekitCharacteristic, HomekitEvent, HomekitService, HomekitTarget, HomekitTargetConfig},
};

#[derive(Default, Clone, Copy)]
struct ThermostatStatus {
    set_point: Option<DegreeCelsius>,
    user_controlled: Option<bool>,
    display_units_sent: bool,
}

pub struct Thermostat {
    name: &'static str,
    zone: HeatingZone,
    temperature: Temperature,
    set_point: SetPoint,
    target_heating_mode: TargetHeatingMode,
    heating_demand: HeatingDemand,
    status: ThermostatStatus,
}

impl Thermostat {
    pub fn new(name: &'static str, zone: HeatingZone) -> Self {
        let (temperature, set_point, target_heating_mode, heating_demand) = match zone {
            //TODO handle multiple radiators properly
            HeatingZone::LivingRoom => (
                zone.room_temperature(),
                SetPoint::Current(Radiator::LivingRoomBig),
                TargetHeatingMode::HeatingZone(HeatingZone::LivingRoom),
                HeatingDemand::Radiator(Radiator::LivingRoomBig),
            ),
            HeatingZone::Bedroom => (
                zone.room_temperature(),
                SetPoint::Current(Radiator::Bedroom),
                TargetHeatingMode::HeatingZone(HeatingZone::Bedroom),
                HeatingDemand::Radiator(Radiator::Bedroom),
            ),
            HeatingZone::Kitchen => (
                zone.room_temperature(),
                SetPoint::Current(Radiator::Kitchen),
                TargetHeatingMode::HeatingZone(HeatingZone::Kitchen),
                HeatingDemand::Radiator(Radiator::Kitchen),
            ),
            HeatingZone::RoomOfRequirements => (
                zone.room_temperature(),
                SetPoint::Current(Radiator::RoomOfRequirements),
                TargetHeatingMode::HeatingZone(HeatingZone::RoomOfRequirements),
                HeatingDemand::Radiator(Radiator::RoomOfRequirements),
            ),
            HeatingZone::Bathroom => (
                zone.room_temperature(),
                SetPoint::Current(Radiator::Bathroom),
                TargetHeatingMode::HeatingZone(HeatingZone::Bathroom),
                HeatingDemand::Radiator(Radiator::Bathroom),
            ),
        };

        Self {
            name,
            zone,
            temperature,
            set_point,
            target_heating_mode,
            heating_demand,
            status: ThermostatStatus::default(),
        }
    }
}

impl Accessory for Thermostat {
    fn get_all_targets(&self) -> Vec<HomekitTargetConfig> {
        vec![
            self.target(HomekitCharacteristic::CurrentTemperature).into_config(),
            self.target(HomekitCharacteristic::TargetTemperature).into_config(),
            self.target(HomekitCharacteristic::CurrentHeatingCoolingState)
                .with_config(serde_json::json!({ "validValues": [0, 1] })),
            self.target(HomekitCharacteristic::TargetHeatingCoolingState)
                .with_config(serde_json::json!({ "validValues": [0, 1, 3] })),
            self.target(HomekitCharacteristic::TemperatureDisplayUnits)
                .into_config(),
        ]
    }

    fn export_state(&mut self, state: &HomeStateValue) -> Vec<HomekitEvent> {
        let mut events = Vec::new();

        if !self.status.display_units_sent {
            self.status.display_units_sent = true;
            //Celsius
            events.push(self.event(HomekitCharacteristic::TemperatureDisplayUnits, serde_json::json!(0)));
        }

        match state {
            HomeStateValue::Temperature(temperature, value) if *temperature == self.temperature => {
                events.push(self.event(HomekitCharacteristic::CurrentTemperature, serde_json::json!(value.0)));
            }
            HomeStateValue::SetPoint(set_point, value) if *set_point == self.set_point => {
                self.status.set_point = Some(*value.to());

                events.push(self.event(HomekitCharacteristic::TargetTemperature, serde_json::json!(value.to().0)));
                if let Some(event) = self.target_state_event() {
                    events.push(event);
                }
            }
            HomeStateValue::TargetHeatingMode(heating_mode, value) if *heating_mode == self.target_heating_mode => {
                let user_controlled = matches!(value, HeatingMode::Manual(_, _));
                self.status.user_controlled = Some(user_controlled);

                if let Some(event) = self.target_state_event() {
                    events.push(event);
                }
            }
            HomeStateValue::HeatingDemand(demand, value) if *demand == self.heating_demand => {
                let state = if value.0 > 0.0 { 1 } else { 0 };
                events.push(self.event(HomekitCharacteristic::CurrentHeatingCoolingState, serde_json::json!(state)));
            }
            _ => {}
        }

        events
    }

    fn process_triggers(&mut self, trigger: &HomekitEvent) -> Vec<HomekitCommand> {
        if trigger.target == self.target(HomekitCharacteristic::TargetTemperature) {
            let target_temp = trigger
                .value
                .as_f64()
                .or_else(|| trigger.value.as_str().and_then(|value| value.parse::<f64>().ok()));

            if let Some(target_temp) = target_temp {
                //rounded to 0.5 degree celsius steps
                let temperature = DegreeCelsius((target_temp * 2.0).round() / 2.0);
                return vec![HomekitCommand::debounced(
                    self.zone_trigger(HeatingRequest::Heat(temperature)),
                )];
            }

            tracing::warn!(
                "Thermostat {} received invalid target temperature payload: {}",
                self.name,
                trigger.value
            );

            return Vec::new();
        }

        if trigger.target == self.target(HomekitCharacteristic::TargetHeatingCoolingState) {
            let state = trigger
                .value
                .as_i64()
                .or_else(|| trigger.value.as_str().and_then(|value| value.parse::<i64>().ok()));

            if let Some(state) = state {
                return match state {
                    0 => {
                        let trigger = self.zone_trigger(HeatingRequest::Off);
                        let target = trigger.target();
                        vec![HomekitCommand::immediate_canceling(trigger, target)]
                    }
                    1 => self
                        .status
                        .set_point
                        .map(|temperature| {
                            HomekitCommand::immediate(self.zone_trigger(HeatingRequest::Heat(temperature)))
                        })
                        .into_iter()
                        .collect(),
                    3 => vec![HomekitCommand::immediate(self.zone_trigger(HeatingRequest::Auto))],
                    unsupported => {
                        tracing::warn!(
                            "Thermostat {} received unsupported TargetHeatingCoolingState value: {}",
                            self.name,
                            unsupported
                        );
                        Vec::new()
                    }
                };
            }

            tracing::warn!(
                "Thermostat {} received invalid target heating state payload: {}",
                self.name,
                trigger.value
            );
        }

        Vec::new()
    }
}

impl Thermostat {
    fn event(&self, characteristic: HomekitCharacteristic, value: serde_json::Value) -> HomekitEvent {
        HomekitEvent {
            target: self.target(characteristic),
            value,
        }
    }

    fn target(&self, characteristic: HomekitCharacteristic) -> HomekitTarget {
        HomekitTarget::new(self.name.to_string(), HomekitService::Thermostat, characteristic)
    }

    fn zone_trigger(&self, request: HeatingRequest) -> UserTrigger {
        UserTrigger::Heating {
            zone: self.zone,
            request,
        }
    }

    fn target_state_event(&self) -> Option<HomekitEvent> {
        let set_point = self.status.set_point?;
        let user_controlled = self.status.user_controlled?;

        let value = if user_controlled {
            1 // Heat (manual override)
        } else if set_point > DegreeCelsius(0.0) {
            3 // Auto (schedule-driven heating)
        } else {
            0 // Off
        };

        Some(self.event(HomekitCharacteristic::TargetHeatingCoolingState, serde_json::json!(value)))
    }
}
