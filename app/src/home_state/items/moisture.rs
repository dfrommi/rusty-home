use r#macro::{EnumVariants, Id};

use super::{DewPoint, Temperature};
use crate::core::domain::Room;
use crate::core::time::{DateTime, Duration};
use crate::core::timeseries::DataFrame;
use crate::core::unit::DegreeCelsius;
use crate::home_state::calc::{DerivedStateProvider, StateCalculationContext};
use crate::t;

// Roughly 80% surface RH. A short crossing alone does not establish mould risk.
pub(super) const AT_RISK_MARGIN: DegreeCelsius = DegreeCelsius(3.0);

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum DewPointMargin {
    BedroomCorner,
}

pub struct DewPointMarginStateProvider;

impl DerivedStateProvider<DewPointMargin, DegreeCelsius> for DewPointMarginStateProvider {
    fn calculate_current(&self, id: DewPointMargin, ctx: &StateCalculationContext) -> Option<DegreeCelsius> {
        let surface = ctx.get(Temperature::BedroomCorner)?.value;
        let dew_point = ctx.get(DewPoint::Room(Room::Bedroom))?.value;
        ctx.trace(id, "surface", surface);
        ctx.trace(id, "dew_point", dew_point);
        let margin = surface - dew_point;
        margin.0.is_finite().then_some(margin)
    }
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum MoistureExposure {
    BedroomCorner,
}

pub struct MoistureExposureStateProvider;

impl DerivedStateProvider<MoistureExposure, Duration> for MoistureExposureStateProvider {
    fn calculate_current(&self, id: MoistureExposure, ctx: &StateCalculationContext) -> Option<Duration> {
        ctx.get(DewPointMargin::BedroomCorner)?;
        let now = t!(now);
        let window = t!(24 hours);
        ctx.trace(id, "window_hours", window.as_hours_f64());
        ctx.trace(id, "margin_threshold_k", AT_RISK_MARGIN);
        let since = now - window;
        let margins = ctx.all_since(DewPointMargin::BedroomCorner, since)?;
        Some(exposure(&margins, since, now))
    }
}

// Count the time each recorded margin was active. Clip the predecessor to the
// window and do not infer exposure before the first available reading.
fn exposure(margins: &DataFrame<DegreeCelsius>, since: DateTime, now: DateTime) -> Duration {
    let ends = margins.iter_dt().skip(1).chain([now]);
    let mut total = Duration::zero();
    for (point, end) in margins.iter().zip(ends) {
        if point.value < AT_RISK_MARGIN {
            total = total + end.elapsed_since(point.timestamp.max(since));
        }
    }
    // Persist completed minutes, not a new duration on every calculation tick.
    Duration::minutes(total.as_minutes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::timeseries::DataPoint;

    #[test]
    fn counts_separate_wet_intervals_including_the_open_interval_only_within_the_last_day() {
        let now = t!(now);
        let margins = DataFrame::new([
            DataPoint::new(DegreeCelsius(2.0), now - t!(30 hours)),
            DataPoint::new(DegreeCelsius(3.0), now - t!(22 hours)),
            DataPoint::new(DegreeCelsius(1.0), now - t!(8 hours)),
        ]);
        assert_eq!(exposure(&margins, now - t!(24 hours), now), t!(10 hours));
    }

    #[test]
    fn first_wet_reading_does_not_backfill_missing_history() {
        let now = t!(now);
        let margins = DataFrame::new([DataPoint::new(DegreeCelsius(2.0), now)]);
        assert_eq!(exposure(&margins, now - t!(24 hours), now), Duration::zero());
    }
}
