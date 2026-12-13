use super::ControlLimits;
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

    if matches!(mode.value, HeatingMode::Off(_)) {
        return Some(Percent(0.0));
    }
    let reference_opening = ctx.get(ValveOpening::Configured(radiator))?;
    let last_change_time = reference_opening.timestamp;
    let adjustments = ctx.all_since(
        ValveOpeningAdjustment::Combined(radiator),
        last_change_time.max(t!(30 minutes ago)),
    )?;
    let barely_warm_output = ctx.get(ValveOpening::BarelyWarm(radiator))?.value;

    let is_heating_now = ctx.get(HeatingActive::Radiator(radiator))?.value;

    calculate_opening(
        radiator,
        mode,
        adjustments,
        is_heating_now,
        barely_warm_output,
        reference_opening,
    )
}

fn calculate_opening(
    radiator: Radiator,
    mode: DataPoint<HeatingMode>,
    adjustments: DataFrame<AdjustmentDirection>,
    is_heating_now: bool,
    barely_warm_output: Percent,
    reference_opening: DataPoint<Percent>,
) -> Option<Percent> {
    let adjustment = adjustments.last()?.value.clone();

    let limits = ControlLimits::new(&radiator, &mode.value);

    if adjustment == AdjustmentDirection::MustOff {
        tracing::debug!(%radiator, "Radiator {} must off -> setting output to 0%", radiator);
        return Some(Percent(0.0));
    }

    // A previous cycle's opening and adjustment timer do not apply to a new start.
    if !is_heating_now {
        let output = limits.clamp(barely_warm_output);
        tracing::debug!(
            %radiator, ?adjustment, mode = ?mode.value, minimum = %limits.min_output, maximum = %limits.max_output,
            "Radiator {radiator} idle: barely-warm estimate {barely_warm_output}, next start opening {output}"
        );
        return Some(output);
    }

    if !adjustment_needed(&adjustments, &reference_opening.timestamp, &mode) {
        tracing::debug!(
            %radiator,
            last_changed_at = reference_opening.timestamp.elapsed().to_iso_string(),
            ?adjustment,
            "No adjustment needed for {radiator}, keeping opening at {}", reference_opening.value
        );
        return Some(reference_opening.value);
    }

    let output = match adjustment {
        AdjustmentDirection::MustOff => unreachable!("MustOff handled before the adjustment timer"),
        AdjustmentDirection::MustDecrease | AdjustmentDirection::ShouldDecrease => {
            reference_opening.value - limits.step
        }
        AdjustmentDirection::MustIncrease | AdjustmentDirection::ShouldIncrease => {
            reference_opening.value + limits.step
        }
        AdjustmentDirection::Hold => reference_opening.value,
    };

    let limited_output = limits.clamp(output);
    tracing::debug!(
        %radiator, ?adjustment, mode = ?mode.value, step = %limits.step,
        minimum = %limits.min_output, maximum = %limits.max_output,
        "Radiator {radiator} {adjustment:?}: current opening {}, requested {output}, after limits {limited_output}",
        reference_opening.value
    );
    Some(limited_output)
}

//Gap: current_opening is not necessarily updated when adjustment was applied (keeps same value)
//Maybe that belongs to the automation?
fn adjustment_needed(
    adjustments: &DataFrame<AdjustmentDirection>,
    opening_last_changed: &DateTime,
    mode: &DataPoint<HeatingMode>,
) -> bool {
    //Avoid flood of adjustments
    if opening_last_changed.elapsed() < t!(30 seconds) {
        tracing::debug!(
            "Last opening change was {} ago, skipping adjustment",
            opening_last_changed.elapsed()
        );
        return false;
    }

    //Mode change since last adjustment?
    if mode.timestamp > *opening_last_changed {
        tracing::debug!("New heating mode since last change. Adjustment needed.");
        return true;
    }

    //Adjust every 10 minutes at least
    if opening_last_changed.elapsed() > t!(10 minutes) {
        tracing::debug!("Last opening change was more than 10 minutes ago. Adjustment needed.");
        return true;
    }

    //Same direction already applied?
    let mut new_adjustment_after_last_change = false;
    let mut new_adjustment_in_same_direction = false;
    if let Some((previous, latest)) = adjustments.last2() {
        use AdjustmentDirection::*;

        new_adjustment_after_last_change = latest.timestamp > *opening_last_changed;

        if matches!(previous.value, MustIncrease | ShouldIncrease | Hold)
            && matches!(latest.value, MustIncrease | ShouldIncrease | Hold)
        {
            new_adjustment_in_same_direction = true;
        }

        if matches!(previous.value, MustDecrease | ShouldDecrease | Hold)
            && matches!(latest.value, MustDecrease | ShouldDecrease | Hold)
        {
            new_adjustment_in_same_direction = true;
        }
    }

    if new_adjustment_after_last_change && !new_adjustment_in_same_direction {
        tracing::debug!("New adjustment in different direction since last change. Adjustment needed.");
        return true;
    }

    tracing::debug!("No new adjustment needed since last change.");

    false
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
                let opening = calculate_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                    DataFrame::new([DataPoint::new(adjustment, t!(now))]),
                    true,
                    Percent(20.0),
                    DataPoint::new(Percent(current), t!(11 minutes ago)),
                );
                assert_eq!(opening, Some(Percent(expected)));
            }
        })
        .await;
    }

    #[tokio::test]
    async fn start_after_off_respects_radiator_minimum_and_mode_maximum() {
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        now.eval_timeshifted(async {
            for (mode, estimate, expected) in [(HeatingMode::Comfort, 8.0, 12.0), (HeatingMode::Away, 45.0, 30.0)] {
                let opening = calculate_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(mode, t!(1 hours ago)),
                    DataFrame::new([DataPoint::new(Hold, t!(now))]),
                    false,
                    Percent(estimate),
                    DataPoint::new(Percent(0.0), t!(now)),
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
                let opening = calculate_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                    DataFrame::new([
                        DataPoint::new(Hold, t!(5 minutes ago)),
                        DataPoint::new(adjustment, t!(now)),
                    ]),
                    true,
                    Percent(15.0),
                    DataPoint::new(Percent(20.0), t!(5 minutes ago)),
                );
                assert_eq!(opening, Some(Percent(expected)));
            }
        })
        .await;
    }

    #[tokio::test]
    async fn idle_radiator_arms_the_barely_warm_on_position() {
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        now.eval_timeshifted(async {
            for adjustment in [MustDecrease, ShouldDecrease, Hold] {
                let opening = calculate_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                    DataFrame::new([DataPoint::new(adjustment, t!(now))]),
                    false,
                    Percent(20.0),
                    DataPoint::new(Percent(35.0), t!(now)),
                );
                assert_eq!(opening, Some(Percent(20.0)));
            }
        })
        .await;
    }

    #[tokio::test]
    async fn retained_increases_do_not_boost_a_new_cycle() {
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        now.eval_timeshifted(async {
            for (adjustment, expected) in [(MustIncrease, 20.0), (ShouldIncrease, 20.0), (MustOff, 0.0)] {
                let opening = calculate_opening(
                    Radiator::LivingRoomBig,
                    DataPoint::new(HeatingMode::Comfort, t!(1 hours ago)),
                    DataFrame::new([DataPoint::new(adjustment, t!(20 minutes ago))]),
                    false,
                    Percent(20.0),
                    DataPoint::new(Percent(35.0), t!(11 minutes ago)),
                );
                assert_eq!(opening, Some(Percent(expected)));
            }
        })
        .await;
    }
}
