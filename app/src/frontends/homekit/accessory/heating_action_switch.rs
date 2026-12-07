use super::{Accessory, HomekitCommand};
use crate::{
    core::domain::HeatingZone,
    frontends::homekit::{HomekitCharacteristic, HomekitEvent, HomekitService, HomekitTarget, HomekitTargetConfig},
    trigger::{HeatingRequest, UserTrigger},
};

pub struct HeatingActionSwitch {
    name: &'static str,
    request: HeatingRequest,
    pending_reset: bool,
}

impl HeatingActionSwitch {
    pub fn new(name: &'static str, request: HeatingRequest) -> Self {
        Self {
            name,
            request,
            pending_reset: false,
        }
    }

    fn target(&self) -> HomekitTarget {
        HomekitTarget::new(self.name.to_string(), HomekitService::Switch, HomekitCharacteristic::On)
    }
}

impl Accessory for HeatingActionSwitch {
    fn get_all_targets(&self) -> Vec<HomekitTargetConfig> {
        vec![self.target().into_config()]
    }

    fn export_pending_events(&mut self) -> Vec<HomekitEvent> {
        if self.pending_reset {
            self.pending_reset = false;
            return vec![HomekitEvent {
                target: self.target(),
                value: serde_json::json!(false),
            }];
        }

        Vec::new()
    }

    fn process_triggers(&mut self, trigger: &HomekitEvent) -> Vec<HomekitCommand> {
        if trigger.target != self.target() {
            return Vec::new();
        }

        match trigger.value.as_bool() {
            Some(true) => {
                self.pending_reset = true;
                HeatingZone::variants()
                    .iter()
                    .copied()
                    .map(|zone| {
                        let trigger = UserTrigger::Heating {
                            zone,
                            request: self.request.clone(),
                        };
                        let target = trigger.target();
                        HomekitCommand::immediate_canceling(trigger, target)
                    })
                    .collect()
            }
            Some(false) => Vec::new(),
            None => {
                tracing::warn!("HeatingActionSwitch {} received invalid payload: {}", self.name, trigger.value);
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frontends::homekit::accessory::HomekitCommandPolicy, trigger::UserTriggerTarget};

    fn event(name: &str, value: serde_json::Value) -> HomekitEvent {
        HomekitEvent {
            target: HomekitTarget::new(name.to_string(), HomekitService::Switch, HomekitCharacteristic::On),
            value,
        }
    }

    #[test]
    fn heating_actions_request_the_selected_mode_for_every_zone_and_cancel_pending_setpoints() {
        let expected_zones = HeatingZone::variants();
        for (request, name) in [
            (HeatingRequest::Off, "Heizung aus"),
            (HeatingRequest::Auto, "Heizung Auto"),
        ] {
            let is_off = matches!(request, HeatingRequest::Off);
            let mut switch = HeatingActionSwitch::new(name, request);
            let commands = switch.process_triggers(&event(name, serde_json::json!(true)));
            assert_eq!(commands.len(), expected_zones.len());

            for (command, expected_zone) in commands.into_iter().zip(expected_zones.iter().copied()) {
                assert!(matches!(
                    &command.trigger,
                    UserTrigger::Heating { zone, request }
                        if *zone == expected_zone
                            && match request {
                                HeatingRequest::Off => is_off,
                                HeatingRequest::Auto => !is_off,
                                HeatingRequest::Heat(_) => false,
                            }
                ));
                assert!(matches!(
                    command.policy,
                    HomekitCommandPolicy::Immediate {
                        cancel_pending: Some(target)
                    } if target == UserTriggerTarget::Heating(expected_zone)
                ));
            }
        }
    }

    #[test]
    fn action_switch_resets_without_waiting_for_a_home_state_change() {
        let mut switch = HeatingActionSwitch::new("Heizung aus", HeatingRequest::Off);

        assert_eq!(
            switch
                .process_triggers(&event("Heizung aus", serde_json::json!(true)))
                .len(),
            HeatingZone::variants().len()
        );

        let reset_events = switch.export_pending_events();
        assert_eq!(reset_events.len(), 1);
        assert_eq!(reset_events[0].target, switch.target());
        assert_eq!(reset_events[0].value, serde_json::json!(false));
        assert!(switch.export_pending_events().is_empty());
    }

    #[test]
    fn turning_an_action_switch_off_does_not_issue_another_request() {
        let mut switch = HeatingActionSwitch::new("Heizung Auto", HeatingRequest::Auto);

        assert!(
            switch
                .process_triggers(&event("Heizung Auto", serde_json::json!(false)))
                .is_empty()
        );
        assert!(switch.export_pending_events().is_empty());
    }
}
