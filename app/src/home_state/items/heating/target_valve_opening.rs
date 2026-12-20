use crate::{
    core::domain::Radiator,
    core::{
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
        unit::Percent,
    },
    home_state::{
        AdjustmentDirection, HeatingActive, HeatingMode, TargetHeatingMode, ValveOpening, ValveOpeningAdjustment,
        calc::StateCalculationContext,
    },
    t,
};

pub(super) fn target_valve_opening(radiator: Radiator, ctx: &StateCalculationContext) -> Option<Percent> {
    let mode = ctx.get(TargetHeatingMode::from_radiator(radiator))?;

    if matches!(mode.value, HeatingMode::Off { .. }) {
        return Some(Percent(0.0));
    }
    if !ctx.get(HeatingActive::Radiator(radiator))?.value {
        // A missing room forecast must not block a start. Surface cooldown still applies.
        let adjustment = ctx
            .get(ValveOpeningAdjustment::Combined(radiator))
            .or_else(|| ctx.get(ValveOpeningAdjustment::RadiatorTemperature(radiator)))?
            .value;
        if adjustment == AdjustmentDirection::MustOff {
            tracing::debug!(%radiator, reason="cooldown", "No start during cooldown");
            return Some(Percent(0.0));
        }
        let estimate = ctx.get(ValveOpening::BarelyWarm(radiator))?.value;
        let opening = ControlLimits::new(&radiator, &mode.value).clamp(estimate);
        tracing::debug!(%radiator, mode=%mode.value, reason="initial_opening", %estimate, %opening, "Selected start opening");
        return Some(opening);
    }

    let configured = ctx.get(ValveOpening::Configured(radiator))?;
    let adjustments = ctx.all_since(
        ValveOpeningAdjustment::Combined(radiator),
        configured.timestamp.max(t!(30 minutes ago)),
    )?;
    running_opening(radiator, mode, adjustments, configured)
}

fn running_opening(
    radiator: Radiator,
    mode: DataPoint<HeatingMode>,
    adjustments: DataFrame<AdjustmentDirection>,
    configured: DataPoint<Percent>,
) -> Option<Percent> {
    use AdjustmentDirection::*;
    let adjustment = adjustments.last()?.value;
    let limits = ControlLimits::new(&radiator, &mode.value);
    let current = configured.value;
    let requested = match adjustment {
        MustOff => {
            tracing::debug!(%radiator, reason="cooldown", "Stop without waiting for the observation interval");
            return Some(Percent(0.0));
        }
        MustDecrease | ShouldDecrease => current - limits.step,
        MustIncrease | ShouldIncrease => current + limits.step,
        Hold => current,
    };
    let reason = adjustment_decision(&adjustments, configured.timestamp, mode.timestamp);
    let opening = match reason {
        AdjustmentDecision::WaitForDevice | AdjustmentDecision::Observe => current,
        _ => limits.clamp(requested),
    };
    tracing::debug!(%radiator, ?reason, ?adjustment, %current, %requested, %opening, step=%limits.step,
        minimum=%limits.min_opening, maximum=%limits.max_opening, elapsed=%configured.timestamp.elapsed(),
        "Selected running opening");
    Some(opening)
}

#[derive(Debug)]
enum AdjustmentDecision {
    WaitForDevice,
    ModeChanged,
    ObservationComplete,
    DirectionChanged,
    Observe,
}

fn adjustment_decision(
    adjustments: &DataFrame<AdjustmentDirection>,
    opening_changed: DateTime,
    mode_changed: DateTime,
) -> AdjustmentDecision {
    let elapsed = opening_changed.elapsed();
    if elapsed < t!(30 seconds) {
        return AdjustmentDecision::WaitForDevice;
    }
    if mode_changed > opening_changed {
        return AdjustmentDecision::ModeChanged;
    }
    if elapsed > t!(10 minutes) {
        return AdjustmentDecision::ObservationComplete;
    }
    if let Some((previous, latest)) = adjustments.last2()
        && latest.timestamp > opening_changed
        && direction_changed(previous.value, latest.value)
    {
        return AdjustmentDecision::DirectionChanged;
    }
    AdjustmentDecision::Observe
}

fn direction_changed(previous: AdjustmentDirection, latest: AdjustmentDirection) -> bool {
    use AdjustmentDirection::*;
    // Entering or leaving Hold is not a reversal. Leaving cooldown resets observation.
    matches!(
        (previous, latest),
        (MustOff, _)
            | (_, MustOff)
            | (MustIncrease | ShouldIncrease, MustDecrease | ShouldDecrease)
            | (MustDecrease | ShouldDecrease, MustIncrease | ShouldIncrease)
    )
}

struct ControlLimits {
    step: Percent,
    min_opening: Percent,
    max_opening: Percent,
}

impl ControlLimits {
    fn new(radiator: &Radiator, mode: &HeatingMode) -> Self {
        let (min_opening, step) = match radiator {
            Radiator::LivingRoomBig | Radiator::LivingRoomSmall | Radiator::RoomOfRequirements => {
                (Percent(12.0), Percent(5.0))
            }
            Radiator::Bedroom | Radiator::Kitchen => (Percent(6.0), Percent(3.0)),
            Radiator::Bathroom => (Percent(10.0), Percent(7.0)),
        };

        let max_opening = match mode {
            HeatingMode::EnergySaving => Percent(40.0),
            HeatingMode::Comfort => Percent(50.0),
            HeatingMode::Manual { .. } => Percent(60.0),
            HeatingMode::Sleep => Percent(40.0),
            HeatingMode::Away => Percent(30.0),
            HeatingMode::Off { .. } => Percent(0.0),
        };
        Self {
            step,
            min_opening: min_opening.min(max_opening),
            max_opening,
        }
    }

    fn clamp(&self, output: Percent) -> Percent {
        Percent(output.0.round().clamp(self.min_opening.0, self.max_opening.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AdjustmentDirection::*;

    #[tokio::test]
    async fn active_opening_keeps_the_steps_limits_and_immediate_off() {
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        now.eval_timeshifted(async {
            for (adjustment, current, expected) in [
                (MustIncrease, 20.0, 25.0),
                (ShouldIncrease, 20.0, 25.0),
                (ShouldDecrease, 20.0, 15.0),
                (MustDecrease, 12.0, 12.0),
                (MustIncrease, 50.0, 50.0),
                (MustOff, 50.0, 0.0),
                (Hold, 20.0, 20.0),
            ] {
                let opening = running_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                    DataFrame::new([DataPoint::new(adjustment, t!(now))]),
                    DataPoint::new(Percent(current), t!(11 minutes ago)),
                );
                assert_eq!(opening, Some(Percent(expected)));
            }
        })
        .await;
    }

    #[tokio::test]
    async fn leaving_hold_after_start_respects_observation_interval_except_for_cooldown() {
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        now.eval_timeshifted(async {
            for (adjustment, expected) in [(MustIncrease, 20.0), (ShouldDecrease, 20.0), (MustOff, 0.0)] {
                let opening = running_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                    DataFrame::new([
                        DataPoint::new(Hold, t!(5 minutes ago)),
                        DataPoint::new(adjustment, t!(now)),
                    ]),
                    DataPoint::new(Percent(20.0), t!(5 minutes ago)),
                );
                assert_eq!(opening, Some(Percent(expected)));
            }
        })
        .await;
    }

    #[test]
    fn opening_respects_the_radiator_minimum_and_mode_maximum() {
        let limits = ControlLimits::new(&Radiator::LivingRoomBig, &HeatingMode::Away);
        assert_eq!(limits.clamp(Percent(8.0)), Percent(12.0));
        assert_eq!(limits.clamp(Percent(45.0)), Percent(30.0));
    }

    #[tokio::test]
    async fn reversal_waits_for_the_device_but_not_the_full_observation_interval() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                for (elapsed, expected) in [(t!(29 seconds), 20.0), (t!(30 seconds), 15.0)] {
                    let opening = running_opening(
                        Radiator::LivingRoomBig,
                        DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                        DataFrame::new([
                            DataPoint::new(MustIncrease, t!(1 minutes ago)),
                            DataPoint::new(ShouldDecrease, t!(now)),
                        ]),
                        DataPoint::new(Percent(20.0), t!(now) - elapsed),
                    );
                    assert_eq!(opening, Some(Percent(expected)));
                }
            })
            .await;
    }
}
