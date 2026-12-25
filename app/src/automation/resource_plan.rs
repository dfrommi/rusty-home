use crate::automation::action::{
    AutoTurnOff, BlockAutomation, Dehumidify, FollowDefaultSetting, FollowTargetHeatingDemand, HomeAction,
    InformDeviceState, InformWindowOpen, InitializeHeating, PauseHeatingForVentilation, PurifyAir, RemoteTurnOff,
    UserTriggerAction, VacationCountdown,
};
use crate::command::{
    BuzzDoorTarget, CommandTarget, ControlFanTarget, Display, EnergySavingDevice, Fan, NotificationLight, PowerToggle,
    PushNotifyTarget, PushRecipient, SetEnergySavingTarget, SetHeatingTarget, SetLightNotificationTarget,
    SetPowerTarget,
};
use crate::core::domain::Radiator;
use crate::home_state::FanActivity;
use crate::trigger::{Door, OnOffDevice};

pub struct ResourcePlan {
    pub target: CommandTarget,
    pub rules: Vec<HomeAction>,
    pub history: super::context::ActionHistory,
}

/// Single source of truth: what controls each device and in what order.
/// The first rule to produce a command wins. The global default is appended below.
pub fn resource_plans() -> Vec<ResourcePlan> {
    let plans: Vec<(CommandTarget, Vec<HomeAction>)> = vec![
        // --- Power devices ---
        (
            SetPowerTarget {
                device: PowerToggle::BedroomAirPurifier,
            }
            .into(),
            vec![
                UserTriggerAction::DevicePower(OnOffDevice::BedroomAirPurifier).into(),
                PurifyAir::BedroomSleepPreparation.into(),
                BlockAutomation::AtNight.into(),
                PurifyAir::BedroomAfterVentilation.into(),
            ],
        ),
        (
            SetPowerTarget {
                device: PowerToggle::Dehumidifier,
            }
            .into(),
            vec![
                UserTriggerAction::DevicePower(OnOffDevice::Dehumidifier).into(),
                BlockAutomation::AtNight.into(),
                Dehumidify::Bathroom.into(),
            ],
        ),
        (
            SetPowerTarget {
                device: PowerToggle::InfraredHeater,
            }
            .into(),
            vec![
                AutoTurnOff::IrHeater.into(),
                RemoteTurnOff::InfraredHeater.into(),
                UserTriggerAction::DevicePower(OnOffDevice::InfraredHeater).into(),
            ],
        ),
        (
            SetPowerTarget {
                device: PowerToggle::LivingRoomTvAmbilight,
            }
            .into(),
            vec![UserTriggerAction::DevicePower(OnOffDevice::LivingRoomTvAmbilight).into()],
        ),
        // --- Fan devices ---
        (
            ControlFanTarget {
                device: Fan::BedroomDehumidifier,
            }
            .into(),
            vec![
                RemoteTurnOff::BedroomDehumidifier.into(),
                UserTriggerAction::FanSpeed(FanActivity::BedroomDehumidifier).into(),
                BlockAutomation::AtNight.into(),
                Dehumidify::Bedroom.into(),
            ],
        ),
        (
            ControlFanTarget {
                device: Fan::LivingRoomAirPurifier,
            }
            .into(),
            vec![
                UserTriggerAction::FanSpeed(FanActivity::LivingRoomAirPurifier).into(),
                BlockAutomation::AtNight.into(),
                BlockAutomation::WhenPresenceInLivingRoom.into(),
                PurifyAir::LivingRoom.into(),
            ],
        ),
        // --- Heating devices (one per radiator) ---
        heating_plan(Radiator::LivingRoomBig),
        heating_plan(Radiator::LivingRoomSmall),
        heating_plan(Radiator::Bedroom),
        heating_plan(Radiator::Kitchen),
        heating_plan(Radiator::RoomOfRequirements),
        heating_plan(Radiator::Bathroom),
        // --- Energy saving ---
        (
            SetEnergySavingTarget {
                device: EnergySavingDevice::LivingRoomTv,
            }
            .into(),
            vec![UserTriggerAction::DevicePower(OnOffDevice::LivingRoomTvEnergySaving).into()],
        ),
        // --- Notifications ---
        (
            SetLightNotificationTarget {
                device: NotificationLight::LivingRoom,
            }
            .into(),
            vec![InformWindowOpen::NotificationLightLivingRoom.into()],
        ),
        (
            PushNotifyTarget::WindowOpened(PushRecipient::Dennis).into(),
            vec![InformWindowOpen::PushNotification(PushRecipient::Dennis).into()],
        ),
        (
            PushNotifyTarget::WindowOpened(PushRecipient::Sabine).into(),
            vec![InformWindowOpen::PushNotification(PushRecipient::Sabine).into()],
        ),
        (
            PushNotifyTarget::WashingMachine(PushRecipient::Dennis).into(),
            vec![InformDeviceState::WashingMachine(PushRecipient::Dennis).into()],
        ),
        (
            PushNotifyTarget::WashingMachine(PushRecipient::Sabine).into(),
            vec![InformDeviceState::WashingMachine(PushRecipient::Sabine).into()],
        ),
        (Display::Vacation.into(), vec![VacationCountdown(Display::Vacation).into()]),
        // --- Door ---
        (
            BuzzDoorTarget {
                device: crate::command::Lock::BuildingEntrance,
            }
            .into(),
            vec![UserTriggerAction::OpenDoor(Door::Building).into()],
        ),
    ];

    plans
        .into_iter()
        .map(|(target, mut rules)| {
            rules.push(FollowDefaultSetting::GlobalDefault.into());
            ResourcePlan {
                target,
                rules,
                history: Default::default(),
            }
        })
        .collect()
}

fn heating_plan(radiator: Radiator) -> (CommandTarget, Vec<HomeAction>) {
    (
        SetHeatingTarget { device: radiator }.into(),
        vec![
            PauseHeatingForVentilation::new(radiator).into(),
            InitializeHeating::OnModeChange(radiator).into(),
            FollowTargetHeatingDemand::new(radiator).into(),
        ],
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::core::domain::{HeatingZone, RoomWithWindow};

    #[test]
    fn every_radiator_pauses_for_ventilation_before_following_its_target() {
        for radiator in Radiator::variants() {
            let target: CommandTarget = SetHeatingTarget { device: *radiator }.into();
            let ResourcePlan { rules, .. } = resource_plans()
                .into_iter()
                .find(|plan| plan.target == target)
                .expect("radiator heating plan");
            assert!(matches!(
                rules.as_slice(),
                [
                    HomeAction::PauseHeatingForVentilation(_),
                    HomeAction::InitializeHeating(_),
                    HomeAction::FollowTargetHeatingDemand(_),
                    HomeAction::FollowDefaultSetting(_),
                ]
            ));
        }
        assert_eq!(HeatingZone::Bathroom.room_with_window(), RoomWithWindow::Bedroom);
    }

    #[test]
    fn one_shot_action_target_has_no_default_command() {
        let target: CommandTarget = BuzzDoorTarget {
            device: crate::command::Lock::BuildingEntrance,
        }
        .into();
        let ResourcePlan {
            target: planned_target,
            rules,
            ..
        } = resource_plans()
            .into_iter()
            .find(|plan| plan.target == target)
            .expect("building buzzer plan");

        assert_eq!(planned_target.to_default_command(), None);
        assert!(matches!(
            rules.as_slice(),
            [HomeAction::UserTriggerAction(_), HomeAction::FollowDefaultSetting(_),]
        ));
    }

    #[test]
    fn vacation_display_falls_back_to_blank() {
        use crate::command::{Command, DisplayContent, DisplayNotification};
        let plan = resource_plans()
            .into_iter()
            .find(|p| p.target == Display::Vacation.into())
            .unwrap();
        assert!(matches!(
            plan.rules.as_slice(),
            [HomeAction::VacationCountdown(_), HomeAction::FollowDefaultSetting(_)]
        ));
        assert_eq!(
            plan.target.to_default_command(),
            Some(Command::DisplayNotification(DisplayNotification {
                display: Display::Vacation,
                content: DisplayContent::Blank,
                checkin_interval: None,
            }))
        );
    }

    #[test]
    fn notification_plans_are_keyed_by_their_lockable_targets() {
        let plans = resource_plans();
        let mut targets = HashSet::new();
        for plan in &plans {
            let target = &plan.target;
            assert!(targets.insert(target.clone()), "duplicate resource plan for {target}");
        }

        let light_target: CommandTarget = SetLightNotificationTarget {
            device: NotificationLight::LivingRoom,
        }
        .into();
        let ResourcePlan { rules: light_rules, .. } = plans
            .iter()
            .find(|plan| plan.target == light_target)
            .expect("living-room notification light plan");
        assert!(matches!(
            light_rules.first(),
            Some(HomeAction::InformWindowOpen(InformWindowOpen::NotificationLightLivingRoom))
        ));
        assert!(matches!(light_rules.last(), Some(HomeAction::FollowDefaultSetting(_))));

        for recipient in [PushRecipient::Dennis, PushRecipient::Sabine] {
            let phone_target: CommandTarget = PushNotifyTarget::WindowOpened(recipient).into();
            assert!(plans.iter().any(|plan| plan.target == phone_target));
        }

        let washing_machine_target: CommandTarget = PushNotifyTarget::WashingMachine(PushRecipient::Dennis).into();
        assert!(plans.iter().any(|plan| {
            let rules = &plan.rules;
            plan.target == washing_machine_target
                && matches!(
                    rules.first(),
                    Some(HomeAction::InformDeviceState(InformDeviceState::WashingMachine(
                        PushRecipient::Dennis
                    )))
                )
                && matches!(rules.last(), Some(HomeAction::FollowDefaultSetting(_)))
        }));
    }

    #[test]
    fn dehumidifier_overrides_precede_the_night_block() {
        let plans = resource_plans();

        let bathroom_target: CommandTarget = SetPowerTarget {
            device: PowerToggle::Dehumidifier,
        }
        .into();
        let ResourcePlan {
            rules: bathroom_rules, ..
        } = plans
            .iter()
            .find(|plan| plan.target == bathroom_target)
            .expect("bathroom dehumidifier plan");
        assert!(matches!(
            bathroom_rules.as_slice(),
            [
                HomeAction::UserTriggerAction(_),
                HomeAction::BlockAutomation(BlockAutomation::AtNight),
                HomeAction::Dehumidify(Dehumidify::Bathroom),
                HomeAction::FollowDefaultSetting(_),
            ]
        ));

        let bedroom_target: CommandTarget = ControlFanTarget {
            device: Fan::BedroomDehumidifier,
        }
        .into();
        let ResourcePlan {
            rules: bedroom_rules, ..
        } = plans
            .iter()
            .find(|plan| plan.target == bedroom_target)
            .expect("bedroom dehumidifier plan");
        assert!(matches!(
            bedroom_rules.as_slice(),
            [
                HomeAction::RemoteTurnOff(RemoteTurnOff::BedroomDehumidifier),
                HomeAction::UserTriggerAction(_),
                HomeAction::BlockAutomation(BlockAutomation::AtNight),
                HomeAction::Dehumidify(Dehumidify::Bedroom),
                HomeAction::FollowDefaultSetting(_),
            ]
        ));
    }

    #[test]
    fn ambilight_follows_user_requests_before_its_default() {
        let target: CommandTarget = SetPowerTarget {
            device: PowerToggle::LivingRoomTvAmbilight,
        }
        .into();
        let ResourcePlan { rules, .. } = resource_plans()
            .into_iter()
            .find(|plan| plan.target == target)
            .expect("living-room Ambilight plan");

        assert!(matches!(
            rules.as_slice(),
            [HomeAction::UserTriggerAction(_), HomeAction::FollowDefaultSetting(_)]
        ));
    }
}
