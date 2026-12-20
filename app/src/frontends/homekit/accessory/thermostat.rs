use super::{Accessory, HomekitCommand};
use crate::home_state::{HeatingActive, HeatingMode, HeatingSetPoint, HomeStateValue, TargetHeatingMode};
use crate::trigger::{HeatingRequest, UserTrigger};
use crate::{
    core::domain::HeatingZone,
    core::unit::DegreeCelsius,
    frontends::homekit::{HomekitCharacteristic, HomekitEvent, HomekitService, HomekitTarget, HomekitTargetConfig},
};

pub struct Thermostat {
    name: &'static str,
    zone: HeatingZone,
    set_point: Option<DegreeCelsius>,
    display_units_sent: bool,
}

impl Thermostat {
    pub fn new(name: &'static str, zone: HeatingZone) -> Self {
        Self {
            name,
            zone,
            set_point: None,
            display_units_sent: false,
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

        if !self.display_units_sent {
            self.display_units_sent = true;
            //Celsius
            events.push(self.event(HomekitCharacteristic::TemperatureDisplayUnits, serde_json::json!(0)));
        }

        match state {
            HomeStateValue::Temperature(temperature, value) if *temperature == self.zone.room_temperature() => {
                events.push(self.event(HomekitCharacteristic::CurrentTemperature, serde_json::json!(value.0)));
            }
            HomeStateValue::HeatingSetPoint(HeatingSetPoint::HeatingZone(zone), value) if *zone == self.zone => {
                self.set_point = Some(*value.to());
                events.push(self.event(HomekitCharacteristic::TargetTemperature, serde_json::json!(value.to().0)));
            }
            HomeStateValue::TargetHeatingMode(TargetHeatingMode::HeatingZone(zone), mode) if *zone == self.zone => {
                let state = match mode {
                    HeatingMode::Off { .. } => 0,
                    HeatingMode::Manual { .. } => 1,
                    HeatingMode::Comfort | HeatingMode::Sleep | HeatingMode::EnergySaving | HeatingMode::Away => 3,
                };
                events.push(self.event(HomekitCharacteristic::TargetHeatingCoolingState, serde_json::json!(state)));
            }
            HomeStateValue::HeatingActive(HeatingActive::HeatingZone(zone), active) if *zone == self.zone => {
                events.push(self.event(
                    HomekitCharacteristic::CurrentHeatingCoolingState,
                    serde_json::json!(u8::from(*active)),
                ));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{domain::Radiator, range::Range};
    use crate::home_state::ThermostatSetPoint;
    use HomekitCharacteristic::*;

    #[test]
    fn cycling_off_only_changes_activity_and_heat_reuses_the_zone_target() {
        let zone = HeatingZone::LivingRoom;
        let mut thermostat = Thermostat::new("Test", zone);
        let mode = thermostat.export_state(&HomeStateValue::TargetHeatingMode(
            TargetHeatingMode::HeatingZone(zone),
            HeatingMode::Comfort,
        ));
        assert!(
            mode.iter()
                .any(|e| e.target == thermostat.target(TargetHeatingCoolingState) && e.value == 3)
        );
        let target = thermostat.export_state(&HomeStateValue::HeatingSetPoint(
            HeatingSetPoint::HeatingZone(zone),
            Range::new(DegreeCelsius(19.6), DegreeCelsius(20.0)),
        ));
        assert_eq!(target[0].target, thermostat.target(TargetTemperature));
        assert_eq!(target[0].value, 20.0);
        for active in [true, false, true] {
            if !active {
                assert!(
                    thermostat
                        .export_state(&HomeStateValue::ThermostatSetPoint(
                            ThermostatSetPoint::Radiator(Radiator::LivingRoomBig),
                            Range::new(DegreeCelsius(4.6), DegreeCelsius(5.0))
                        ))
                        .is_empty()
                );
            }
            let events =
                thermostat.export_state(&HomeStateValue::HeatingActive(HeatingActive::HeatingZone(zone), active));
            assert_eq!(events.len(), 1);
            assert_eq!(events[0].target, thermostat.target(CurrentHeatingCoolingState));
            assert_eq!(events[0].value, u8::from(active));
        }
        let heat = thermostat.event(TargetHeatingCoolingState, serde_json::json!(1));
        let commands = thermostat.process_triggers(&heat);
        assert!(matches!(
            commands[0].trigger,
            UserTrigger::Heating {
                request: HeatingRequest::Heat(DegreeCelsius(20.0)),
                ..
            }
        ));
    }

    #[test]
    fn explicit_off_and_manual_heat_do_not_depend_on_the_order_of_setpoint_reports() {
        let zone = HeatingZone::Bedroom;
        let mut thermostat = Thermostat::new("Test", zone);
        for (mode, expected) in [
            (
                HeatingMode::Off {
                    trigger_id: 1_i64.into(),
                },
                0,
            ),
            (
                HeatingMode::Manual {
                    temperature: DegreeCelsius(21.0),
                    trigger_id: 2_i64.into(),
                },
                1,
            ),
            (HeatingMode::Sleep, 3),
        ] {
            let events =
                thermostat.export_state(&HomeStateValue::TargetHeatingMode(TargetHeatingMode::HeatingZone(zone), mode));
            assert!(
                events.iter().any(
                    |event| event.target == thermostat.target(TargetHeatingCoolingState) && event.value == expected
                )
            );
        }
    }
}
