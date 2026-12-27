use r#macro::Id;

use super::{Rule, RuleEvaluationContext, RuleResult};
use crate::{
    command::{Command, ControlFan, Fan, PowerToggle, SetPower},
    core::{
        domain::RoomWithWindow,
        timeseries::DataPoint,
        unit::{FanSpeed, Probability},
    },
    home_state::{Occupancy, Presence, Ventilation},
    t,
};

#[derive(Debug, Clone, Id)]
pub enum PurifyAir {
    BedroomAfterVentilation,
    BedroomSleepPreparation,
    LivingRoom,
}

impl Rule for PurifyAir {
    fn evaluate(&self, ctx: &RuleEvaluationContext) -> anyhow::Result<RuleResult> {
        let command: Option<Command> = match self {
            PurifyAir::BedroomAfterVentilation => {
                decide_bedroom_after_ventilation(ctx.current_dp(Ventilation::Room(RoomWithWindow::Bedroom))?)
                    .map(Command::from)
            }
            PurifyAir::BedroomSleepPreparation => {
                decide_bedroom_sleep(ctx.current(Presence::AtHomeDennis)? || ctx.current(Presence::AtHomeSabine)?)
                    .map(Command::from)
            }
            PurifyAir::LivingRoom => decide_living_room(
                ctx.current_dp(Ventilation::Room(RoomWithWindow::LivingRoom))?,
                ctx.current(Occupancy::LivingRoomCouchShort)?,
            )
            .map(Command::from),
        };

        Ok(command.map_or(RuleResult::Skip, RuleResult::Execute))
    }
}

fn decide_bedroom_after_ventilation(ventilation: DataPoint<bool>) -> Option<SetPower> {
    if ventilation.value {
        tracing::info!("Bedroom ventilation still active; skipping air purification");
        return None;
    }

    let ventilation_done_duration = ventilation.timestamp.elapsed();
    if ventilation_done_duration < t!(15 minutes) {
        tracing::info!("Bedroom ventilation ended less than 15 minutes ago; turning on air purification");
        return Some(SetPower {
            device: PowerToggle::BedroomAirPurifier,
            power_on: true,
        });
    }

    tracing::info!("Bedroom ventilation ended more than 15 minutes ago; skipping air purification");
    None
}

// Keep the evening preparation window independent of heating overrides and cycles.
fn decide_bedroom_sleep(at_home: bool) -> Option<SetPower> {
    if !at_home || !t!(21:00 - 21:15).is_now() {
        return None;
    }
    Some(SetPower {
        device: PowerToggle::BedroomAirPurifier,
        power_on: true,
    })
}

fn decide_living_room(ventilation: DataPoint<bool>, couch_occupancy: Probability) -> Option<ControlFan> {
    let speed = speed_for_couch_occupancy(couch_occupancy);

    if ventilation.value {
        tracing::info!("Living room ventilation still active; skipping air purification");
        return None;
    }

    let ventilation_done_duration = ventilation.timestamp.elapsed();
    if ventilation_done_duration < t!(5 minutes) {
        tracing::info!("Ventilation ended less than 5 minutes ago; skipping air purification");
        return None;
    }

    if ventilation_done_duration < t!(15 minutes) {
        tracing::info!("Ventilation ended less than 15 minutes ago; running air purification");
        return Some(control_living_room_air_purifier(speed));
    }

    tracing::info!("Ventilation ended more than 15 minutes ago; skipping air purification");
    None
}

fn speed_for_couch_occupancy(couch_occupancy: Probability) -> FanSpeed {
    if couch_occupancy.factor() > 0.7 {
        FanSpeed::Low
    } else {
        FanSpeed::Medium
    }
}

fn control_living_room_air_purifier(speed: FanSpeed) -> ControlFan {
    ControlFan {
        device: Fan::LivingRoomAirPurifier,
        speed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            timeseries::DataPoint,
            unit::{FanSpeed, p},
        },
        t,
    };

    use crate::core::time::{DateTime, Duration};

    // ── helpers ──────────────────────────────────────────────────────────────

    fn minutes_ago(n: u64) -> DateTime {
        DateTime::now() - Duration::minutes(n as i64)
    }

    fn ventilation_active() -> DataPoint<bool> {
        DataPoint::new(true, t!(1 minutes ago))
    }

    fn ventilation_ended(mins_ago: u64) -> DataPoint<bool> {
        DataPoint::new(false, minutes_ago(mins_ago))
    }

    fn expected_command(speed: FanSpeed) -> ControlFan {
        ControlFan {
            device: Fan::LivingRoomAirPurifier,
            speed,
        }
    }

    // ── bedroom purifier ──────────────────────────────────────────────────────

    #[test]
    fn bedroom_ventilation_ended_recently_turns_on_purifier() {
        let result = decide_bedroom_after_ventilation(ventilation_ended(10));

        assert_eq!(
            result,
            Some(SetPower {
                device: PowerToggle::BedroomAirPurifier,
                power_on: true,
            })
        );
    }

    #[test]
    fn bedroom_ventilation_ended_long_ago_skips_purification() {
        assert!(decide_bedroom_after_ventilation(ventilation_ended(50)).is_none());
    }

    #[tokio::test]
    async fn bedroom_evening_purification_only_runs_for_fifteen_minutes_when_home() {
        DateTime::from_static_iso("2026-01-01T20:10:00Z")
            .eval_timeshifted(async {
                assert_eq!(
                    decide_bedroom_sleep(true),
                    Some(SetPower {
                        device: PowerToggle::BedroomAirPurifier,
                        power_on: true,
                    })
                );
                assert!(decide_bedroom_sleep(false).is_none());
            })
            .await;
        DateTime::from_static_iso("2026-01-01T20:16:00Z")
            .eval_timeshifted(async {
                assert!(decide_bedroom_sleep(true).is_none());
            })
            .await;
    }

    // ── speed_for_couch_occupancy ─────────────────────────────────────────────
    #[test]
    fn high_couch_occupancy_selects_low_speed() {
        assert_eq!(speed_for_couch_occupancy(p(0.71)), FanSpeed::Low);
    }

    #[test]
    fn exact_occupancy_threshold_selects_low_speed() {
        // factor() > 0.7, so 0.71 → Low; 0.70 is NOT > 0.7 → Medium
        assert_eq!(speed_for_couch_occupancy(p(0.70)), FanSpeed::Medium);
    }

    #[test]
    fn low_couch_occupancy_selects_medium_speed() {
        assert_eq!(speed_for_couch_occupancy(p(0.5)), FanSpeed::Medium);
    }

    #[test]
    fn zero_couch_occupancy_selects_medium_speed() {
        assert_eq!(speed_for_couch_occupancy(p(0.0)), FanSpeed::Medium);
    }

    // ── ventilation currently active ──────────────────────────────────────────

    #[test]
    fn ventilation_active_skips_purification() {
        let result = decide_living_room(ventilation_active(), p(0.5));
        assert!(result.is_none());
    }

    // ── ventilation ended < 15 minutes ago ───────────────────────────────────

    #[test]
    fn ventilation_ended_recently_triggers_purification() {
        let result = decide_living_room(ventilation_ended(10), p(0.5));
        assert!(result.is_some());
    }

    #[test]
    fn ventilation_ended_recently_with_vacant_couch_uses_medium_speed() {
        let result = decide_living_room(ventilation_ended(10), p(0.3));
        assert_eq!(result, Some(expected_command(FanSpeed::Medium)));
    }

    #[test]
    fn ventilation_ended_recently_with_occupied_couch_uses_low_speed() {
        let result = decide_living_room(ventilation_ended(10), p(0.9));
        assert_eq!(result, Some(expected_command(FanSpeed::Low)));
    }

    // ── ventilation ended >= 15 minutes ago ──────────────────────────────────

    #[test]
    fn ventilation_ended_long_ago_skips_purification() {
        let result = decide_living_room(ventilation_ended(50), p(0.5));
        assert!(result.is_none());
    }
}
