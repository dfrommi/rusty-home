use super::{Accessory, HomekitCommand};
use crate::{
    core::unit::FanSpeed,
    frontends::homekit::{HomekitCharacteristic, HomekitEvent, HomekitService, HomekitTarget, HomekitTargetConfig},
    home_state::{FanActivity, HomeStateValue},
    trigger::UserTrigger,
};

const MIN_STEP: f64 = 100.0 / 3.0;

pub struct Fan {
    name: &'static str,
    activity: FanActivity,
    speed: FanSpeed,
    last_running_speed: FanSpeed,
}

impl Fan {
    pub fn new(name: &'static str, activity: FanActivity) -> Self {
        Self {
            name,
            activity,
            speed: FanSpeed::Off,
            last_running_speed: FanSpeed::Low,
        }
    }
}

impl Accessory for Fan {
    fn get_all_targets(&self) -> Vec<HomekitTargetConfig> {
        vec![
            self.target(HomekitCharacteristic::Active).into_config(),
            self.target(HomekitCharacteristic::RotationSpeed)
                .with_config(serde_json::json!({ "minStep": MIN_STEP })),
        ]
    }

    fn export_state(&mut self, state: &HomeStateValue) -> Vec<HomekitEvent> {
        match state {
            HomeStateValue::FanActivity(activity, speed) if *activity == self.activity => {
                self.apply_speed(*speed);

                let speed_percent = speed_to_percent(*speed);
                let active = speed.is_on();

                vec![
                    self.event(HomekitCharacteristic::Active, serde_json::json!(if active { 1 } else { 0 })),
                    self.event(HomekitCharacteristic::RotationSpeed, serde_json::json!(speed_percent)),
                ]
            }
            _ => Vec::new(),
        }
    }

    fn process_triggers(&mut self, trigger: &HomekitEvent) -> Vec<HomekitCommand> {
        if trigger.target == self.target(HomekitCharacteristic::Active) {
            if let Some(is_on) = value_to_bool(&trigger.value) {
                let speed = if is_on { self.last_running_speed } else { FanSpeed::Off };
                return self
                    .command_with_state(speed, CommandPolicy::ImmediateCanceling)
                    .into_iter()
                    .collect();
            }

            tracing::warn!("Fan {} received invalid Active payload: {}", self.name, trigger.value);
            return Vec::new();
        }

        if trigger.target == self.target(HomekitCharacteristic::RotationSpeed) {
            if let Some(percent) = value_to_f64(&trigger.value) {
                let speed = percent_to_speed(percent);
                return self
                    .command_with_state(speed, CommandPolicy::Debounced)
                    .into_iter()
                    .collect();
            }

            tracing::warn!("Fan {} received invalid RotationSpeed payload: {}", self.name, trigger.value);
            return Vec::new();
        }

        Vec::new()
    }
}

impl Fan {
    fn target(&self, characteristic: HomekitCharacteristic) -> HomekitTarget {
        HomekitTarget::new(self.name.to_string(), HomekitService::Fanv2, characteristic)
    }

    fn event(&self, characteristic: HomekitCharacteristic, value: serde_json::Value) -> HomekitEvent {
        HomekitEvent {
            target: self.target(characteristic),
            value,
        }
    }

    fn apply_speed(&mut self, speed: FanSpeed) {
        self.speed = speed;
        if speed.is_on() {
            self.last_running_speed = speed;
        }
    }

    fn command_with_state(&mut self, speed: FanSpeed, policy: CommandPolicy) -> Option<HomekitCommand> {
        if matches!(policy, CommandPolicy::Debounced) && speed == self.speed {
            return None;
        }

        self.apply_speed(speed);

        let trigger = UserTrigger::FanSpeed {
            fan: self.activity,
            speed,
        };

        Some(match policy {
            CommandPolicy::Debounced => HomekitCommand::debounced(trigger),
            CommandPolicy::ImmediateCanceling => {
                let target = trigger.target();
                HomekitCommand::immediate_canceling(trigger, target)
            }
        })
    }
}

#[derive(Clone, Copy)]
enum CommandPolicy {
    Debounced,
    ImmediateCanceling,
}

fn speed_to_percent(speed: FanSpeed) -> f64 {
    match speed {
        FanSpeed::Off => 0.0,
        FanSpeed::Low => MIN_STEP,
        FanSpeed::Medium => 2.0 * MIN_STEP,
        FanSpeed::High => 100.0,
    }
}

fn percent_to_speed(percent: f64) -> FanSpeed {
    if percent <= 0.0 {
        FanSpeed::Off
    } else if percent <= MIN_STEP {
        FanSpeed::Low
    } else if percent <= 2.0 * MIN_STEP {
        FanSpeed::Medium
    } else {
        FanSpeed::High
    }
}

fn value_to_bool(value: &serde_json::Value) -> Option<bool> {
    value
        .as_bool()
        .or_else(|| value.as_i64().map(|v| v != 0))
        .or_else(|| value.as_f64().map(|v| (v - 0.0).abs() > f64::EPSILON))
        .or_else(|| {
            value.as_str().and_then(|raw| match raw.to_lowercase().as_str() {
                "true" | "1" => Some(true),
                "false" | "0" => Some(false),
                _ => None,
            })
        })
}

fn value_to_f64(value: &serde_json::Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(|v| v as f64))
        .or_else(|| value.as_str().and_then(|raw| raw.parse::<f64>().ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_on_restores_the_last_running_speed() {
        let activity = FanActivity::BedroomDehumidifier;
        let mut fan = Fan::new("test", activity);
        for speed in [FanSpeed::High, FanSpeed::Off] {
            fan.export_state(&HomeStateValue::FanActivity(activity, speed));
        }
        let on = fan.event(HomekitCharacteristic::Active, serde_json::json!(1));
        let commands = fan.process_triggers(&on);
        assert!(matches!(
            commands.as_slice(),
            [HomekitCommand {
                trigger: UserTrigger::FanSpeed {
                    speed: FanSpeed::High,
                    ..
                },
                ..
            }]
        ));
    }

    #[test]
    fn rotation_speed_round_trips_at_each_step() {
        for speed in [FanSpeed::Off, FanSpeed::Low, FanSpeed::Medium, FanSpeed::High] {
            assert_eq!(percent_to_speed(speed_to_percent(speed)), speed);
        }
        assert_eq!(percent_to_speed(1.0), FanSpeed::Low);
        assert_eq!(percent_to_speed(34.0), FanSpeed::Medium);
        assert_eq!(percent_to_speed(67.0), FanSpeed::High);
    }
}
