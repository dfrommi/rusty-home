use anyhow::Result;
use r#macro::Id;

use crate::{
    command::{HeatingTargetState, SetHeating},
    core::{domain::Radiator, time::DateTime, timeseries::DataPoint},
    home_state::{ControlMode, HeatingControlMode, PanelWarmth, PanelWarmthDemand, Ventilation},
    t,
    trigger::UserTriggerTarget,
};

use super::{Rule, RuleEvaluationContext, RuleResult};

#[derive(Debug, Clone, Id)]
pub struct PauseHeatingForVentilation {
    radiator: Radiator,
}

impl PauseHeatingForVentilation {
    pub fn new(radiator: Radiator) -> Self {
        Self { radiator }
    }
}

impl Rule for PauseHeatingForVentilation {
    fn evaluate(&self, ctx: &RuleEvaluationContext) -> Result<RuleResult> {
        let zone = self.radiator.heating_zone();
        let ventilation = ctx.current_dp(Ventilation::Room(zone.room_with_window()))?;
        let mode = ctx.snapshot().get(HeatingControlMode::HeatingZone(zone));

        let manual_request_ts = match mode.map(|point| point.value) {
            Some(ControlMode::Manual { trigger_id, .. } | ControlMode::Off { trigger_id }) => ctx
                .latest_trigger(UserTriggerTarget::Heating(zone))
                .filter(|trigger| trigger.id == trigger_id)
                .map(|trigger| trigger.timestamp),
            _ => None,
        };

        // Missing heating inputs must never prevent an active ventilation pause.
        let warmth = ctx
            .snapshot()
            .get(PanelWarmthDemand::HeatingZone(zone))
            .map_or(PanelWarmth::None, |d| d.value);
        if !should_pause(&ventilation, warmth, manual_request_ts) {
            return Ok(RuleResult::Skip);
        }
        Ok(RuleResult::Execute(
            SetHeating {
                device: self.radiator,
                target_state: HeatingTargetState::Off,
            }
            .into(),
        ))
    }
}

fn should_pause(ventilation: &DataPoint<bool>, warmth: PanelWarmth, manual_request_ts: Option<DateTime>) -> bool {
    if manual_request_ts.is_some_and(|timestamp| !ventilation.value || timestamp > ventilation.timestamp) {
        tracing::info!("Manual request bypasses ventilation pause; allowing normal heating control");
        return false;
    }

    if ventilation.value {
        tracing::info!(reason = "ventilation", "Ventilation is active; pausing heating");
        return true;
    }

    let delay = match warmth {
        PanelWarmth::Sustained | PanelWarmth::Bedtime => t!(5 minutes),
        PanelWarmth::None => t!(20 minutes),
    };

    if ventilation.timestamp.elapsed() < delay {
        tracing::info!(%delay, reason="post_ventilation", "Waiting after ventilation");
        return true;
    }

    tracing::info!("Post-ventilation pause finished; allowing normal heating control");
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn completed_ventilation(finished: DateTime) -> DataPoint<bool> {
        DataPoint::new(false, finished)
    }

    #[tokio::test]
    async fn only_a_manual_request_strictly_after_activation_bypasses_active_ventilation() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let started = t!(10 minutes ago);
                let ventilation = DataPoint::new(true, started);
                for (manual_request, expected_pause) in [
                    (None, true),
                    (Some(started - t!(1 minutes)), true),
                    (Some(started - t!(10 seconds)), true),
                    (Some(started), true),
                    (Some(started + t!(1 seconds)), false),
                ] {
                    assert_eq!(should_pause(&ventilation, PanelWarmth::None, manual_request), expected_pause);
                }
            })
            .await;
    }

    #[tokio::test]
    async fn an_active_manual_request_is_never_cancelled_after_closing() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let finished = t!(1 minutes ago);
                let ventilation = completed_ventilation(finished);
                for requested in [t!(30 minutes ago), finished - t!(5 minutes), finished, t!(now)] {
                    assert!(!should_pause(&ventilation, PanelWarmth::None, Some(requested)));
                }
            })
            .await;
    }

    #[tokio::test]
    async fn a_new_ventilation_session_invalidates_an_earlier_manual_bypass() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let ventilation = DataPoint::new(true, t!(5 minutes ago));
                assert!(should_pause(&ventilation, PanelWarmth::None, Some(t!(25 minutes ago))));
                assert!(!should_pause(&ventilation, PanelWarmth::None, Some(t!(1 minutes ago))));
            })
            .await;
    }

    #[tokio::test]
    async fn post_ventilation_pause_uses_the_delay_for_the_warmth_request() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                for (mode, before_delay, delay) in [
                    (PanelWarmth::Sustained, t!(299 seconds), t!(5 minutes)),
                    (PanelWarmth::None, t!(1199 seconds), t!(20 minutes)),
                ] {
                    for (elapsed, expected_pause) in [
                        (before_delay, true),
                        (delay.clone(), false),
                        (delay + t!(1 minutes), false),
                    ] {
                        let finished = t!(now) - elapsed.clone();

                        assert_eq!(
                            should_pause(&completed_ventilation(finished), mode, None),
                            expected_pause,
                            "warmth {mode:?}, elapsed {elapsed:?}"
                        );
                    }
                }
            })
            .await;
    }

    #[tokio::test]
    async fn a_first_closed_datapoint_is_treated_like_a_recent_closing() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let ventilation = DataPoint::new(false, t!(now));
                assert!(should_pause(&ventilation, PanelWarmth::Sustained, None));
            })
            .await;
    }
}
