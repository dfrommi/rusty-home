use super::{Rule, RuleEvaluationContext, RuleResult};
use crate::{
    command::{ControlFan, Fan, PowerToggle, SetPower},
    core::domain::{Room, RoomWithWindow},
    core::unit::{
        DegreeCelsius,
        FanSpeed::{High, Medium},
    },
    home_state::{DewPoint, FanActivity, Presence, RiskOfMould, Ventilation},
    t,
};
use anyhow::Result;
use infrastructure::TraceContext;
use r#macro::{EnumVariants, Id};

#[derive(Debug, Clone, Id, EnumVariants)]
pub enum Dehumidify {
    Bathroom,
    Bedroom,
}

impl Rule for Dehumidify {
    fn evaluate(&self, ctx: &RuleEvaluationContext) -> Result<RuleResult> {
        match self {
            Self::Bathroom => {
                if !ctx.current(RiskOfMould::Bathroom)? {
                    tracing::info!("No mould risk; skipping bathroom dehumidification");
                    return Ok(RuleResult::Skip);
                }
                tracing::info!("Risk of mould detected; dehumidifying bathroom");
                Ok(RuleResult::Execute(
                    SetPower {
                        device: PowerToggle::Dehumidifier,
                        power_on: true,
                    }
                    .into(),
                ))
            }
            Self::Bedroom => {
                if !should_dehumidify_bedroom(ctx)? {
                    return Ok(RuleResult::Skip);
                }
                let speed = if t!(20:00 - 11:00).is_now() { Medium } else { High };

                Ok(RuleResult::Execute(
                    ControlFan {
                        device: Fan::BedroomDehumidifier,
                        speed,
                    }
                    .into(),
                ))
            }
        }
    }
}

fn should_dehumidify_bedroom(ctx: &RuleEvaluationContext) -> Result<bool> {
    let mould_risk = ctx.current(RiskOfMould::Bedroom)?;
    let current_fan_state = ctx.current_dp(FanActivity::BedroomDehumidifier)?;
    let current_dewpoint = ctx.current(DewPoint::Room(Room::Bedroom))?;
    let current_outside_dewpoint = ctx.current(DewPoint::Outside)?;
    let current_dewpoint_diff = current_dewpoint - current_outside_dewpoint;
    let last_ventilation = ctx.current_dp(Ventilation::Room(RoomWithWindow::Bedroom))?.timestamp;
    // AtNight already blocks actual sleep. Keep the bedroom quiet before bed and
    // before morning airing even if the heating is manually overridden.
    let quiet_hours = (ctx.current(Presence::AtHomeDennis)? || ctx.current(Presence::AtHomeSabine)?)
        && (t!(21:00 - 5:30).is_now()
            || t!(5:20 - 12:30)
                .active()
                .is_some_and(|morning| !morning.contains(&last_ventilation)));

    TraceContext::current()
        .record("mould_risk", mould_risk.to_string())
        .record("dewpoint", current_dewpoint.to_string())
        .record("outside_dewpoint", current_outside_dewpoint.to_string())
        .record("dewpoint_diff", current_dewpoint_diff.to_string())
        .record("quiet_hours", quiet_hours.to_string());

    if !mould_risk {
        tracing::info!("No bedroom mould risk; skipping dehumidification");
        return Ok(false);
    }

    if quiet_hours {
        tracing::info!("Bedroom quiet hours; skipping bedroom dehumidification");
        return Ok(false);
    }

    if current_fan_state.value.is_on() && current_fan_state.timestamp.elapsed() > t!(30 minutes) {
        tracing::info!("Dehumidifier fan running for more than 30 minutes; stopping");
        return Ok(false);
    }

    if current_fan_state.value.is_off() && current_fan_state.timestamp.elapsed() < t!(60 minutes) {
        tracing::info!("Dehumidifier fan ran within the last 60 minutes; skipping");
        return Ok(false);
    }

    if last_ventilation.elapsed() < t!(45 minutes) {
        tracing::info!("Ventilated within the last 45 minutes; skipping dehumidification");
        return Ok(false);
    }

    if current_dewpoint_diff < DegreeCelsius(4.0) {
        tracing::info!(
            "Dewpoint close to outside (less than 4 degrees); skipping dehumidification. Diff: {current_dewpoint_diff}"
        );
        return Ok(false);
    }

    //TODO compare with room temperature. Value optimized for about 19 degrees
    let above_dewpoint = hysteresis_above(
        current_fan_state.value.is_on(),
        current_dewpoint,
        (DegreeCelsius(10.0), DegreeCelsius(10.5)),
    );

    if above_dewpoint {
        tracing::info!("Dewpoint high enough; dehumidifying bedroom");
        Ok(true)
    } else {
        tracing::info!("Dewpoint low enough; skipping dehumidification");
        Ok(false)
    }
}

fn hysteresis_above<T>(is_active: bool, current: T, range: (T, T)) -> bool
where
    T: PartialOrd + std::fmt::Display,
{
    let (low, high) = if range.0 < range.1 {
        (range.0, range.1)
    } else {
        (range.1, range.0)
    };

    if current > high {
        tracing::debug!("Value {current} is above high threshold {high}; enabled");
        return true;
    } else if current < low {
        tracing::debug!("Value {current} is below low threshold {low}; disabled");
        return false;
    }

    //in hysteresis range
    if is_active {
        tracing::debug!(
            "Value {current} is within hysteresis range ({low} - {high}) and currently active; remains enabled"
        );

        true
    } else {
        tracing::debug!(
            "Value {current} is within hysteresis range ({low} - {high}) and currently inactive; remains disabled"
        );

        false
    }
}
