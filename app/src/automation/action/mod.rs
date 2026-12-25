mod block_automation;
mod dehumidify;
mod follow_default_setting;
mod heating;
mod inform_device_state;
mod inform_window_open;
mod purify_air;
mod remote_turn_off;
mod user_trigger_action;
mod vacation_countdown;

use super::RuleEvaluationContext;
use crate::{command::Command, trigger::UserTriggerId};
use anyhow::Result;
use std::fmt::Display;

pub use block_automation::BlockAutomation;
pub use dehumidify::Dehumidify;
pub use follow_default_setting::FollowDefaultSetting;
pub use heating::*;
pub use inform_device_state::InformDeviceState;
pub use inform_window_open::InformWindowOpen;
pub use purify_air::PurifyAir;
pub use remote_turn_off::RemoteTurnOff;
pub use user_trigger_action::UserTriggerAction;
pub use vacation_countdown::VacationCountdown;

#[derive(Debug, Clone)]
pub enum RuleResult {
    ExecuteDefault,
    Execute(Command),
    ExecuteTrigger(Command, UserTriggerId),
    Skip,
}

pub trait Rule {
    fn evaluate(&self, ctx: &RuleEvaluationContext) -> Result<RuleResult>;
}

#[derive(Debug, Clone, derive_more::From, r#macro::IdDelegation)]
pub enum HomeAction {
    VacationCountdown(VacationCountdown),
    Dehumidify(Dehumidify),
    InformDeviceState(InformDeviceState),
    InformWindowOpen(InformWindowOpen),
    PurifyAir(PurifyAir),
    AutoTurnOff(AutoTurnOff),
    FollowDefaultSetting(FollowDefaultSetting),
    UserTriggerAction(UserTriggerAction),
    InitializeHeating(InitializeHeating),
    FollowTargetHeatingDemand(FollowTargetHeatingDemand),
    PauseHeatingForVentilation(PauseHeatingForVentilation),
    BlockAutomation(BlockAutomation),
    RemoteTurnOff(RemoteTurnOff),
}

impl Display for HomeAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ext_id = self.ext_id();
        write!(f, "{}::{}", ext_id.type_name(), ext_id.variant_name())
    }
}

impl HomeAction {
    pub fn evaluate(&self, ctx: &RuleEvaluationContext) -> Result<RuleResult> {
        match self {
            HomeAction::VacationCountdown(rule) => rule.evaluate(ctx),
            HomeAction::Dehumidify(rule) => rule.evaluate(ctx),
            HomeAction::InformDeviceState(rule) => rule.evaluate(ctx),
            HomeAction::InformWindowOpen(rule) => rule.evaluate(ctx),
            HomeAction::PurifyAir(rule) => rule.evaluate(ctx),
            HomeAction::AutoTurnOff(rule) => rule.evaluate(ctx),
            HomeAction::FollowDefaultSetting(rule) => rule.evaluate(ctx),
            HomeAction::UserTriggerAction(rule) => rule.evaluate(ctx),
            HomeAction::InitializeHeating(rule) => rule.evaluate(ctx),
            HomeAction::FollowTargetHeatingDemand(rule) => rule.evaluate(ctx),
            HomeAction::PauseHeatingForVentilation(rule) => rule.evaluate(ctx),
            HomeAction::BlockAutomation(rule) => rule.evaluate(ctx),
            HomeAction::RemoteTurnOff(rule) => rule.evaluate(ctx),
        }
    }
}
