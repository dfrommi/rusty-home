use crate::core::domain::Room;
use crate::core::math::DataFrameStatsExt;
use crate::core::time::{DateTimeRange, Duration};
use crate::core::timeseries::interpolate::LinearInterpolator;
use crate::core::unit::{DegreeCelsius, Percent};
use crate::home_state::RelativeHumidity;
use crate::home_state::calc::{DerivedStateProvider, StateCalculationContext};
use crate::t;
use r#macro::{EnumVariants, Id};

use super::dewpoint::DewPoint;
use super::moisture::{AT_RISK_MARGIN, DewPointMargin, MoistureExposure};

// Provisional intervention thresholds, not a prediction of mould growth.
// Act before a roughly ten-hour wet night ends. Allow some drying beyond
// 3 K, but do not keep requesting it all day after successful ventilation.
const SUSTAINED_HOURS: i64 = 6;
const RECOVERED_MARGIN: DegreeCelsius = DegreeCelsius(4.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, EnumVariants, Id)]
pub enum RiskOfMould {
    Bathroom,
    Bedroom,
}

pub struct RiskOfMouldStateProvider;

impl DerivedStateProvider<RiskOfMould, bool> for RiskOfMouldStateProvider {
    fn calculate_current(&self, id: RiskOfMould, ctx: &StateCalculationContext) -> Option<bool> {
        match id {
            RiskOfMould::Bathroom => Self::calculate_bathroom(ctx),
            RiskOfMould::Bedroom => Self::calculate_bedroom(ctx),
        }
    }
}

impl RiskOfMouldStateProvider {
    fn calculate_bathroom(ctx: &StateCalculationContext) -> Option<bool> {
        let humidity = ctx.get(RelativeHumidity::Room(Room::Bathroom))?;

        if humidity.value < Percent(70.0) {
            tracing::trace!("Humidity of shower-sensor is below 70%, no risk of mould");
            return Some(false);
        }

        let this_dp = ctx.get(DewPoint::BathroomShower)?;
        let ref_dp = Self::get_reference_dewpoint(RiskOfMould::Bathroom, ctx)?;

        let risk = this_dp.value.0 - ref_dp.0 > 3.0;

        tracing::trace!(
            "Risk is {}. Dewpoint is {}, reference dewpoint is {}, threshold is 3.0",
            if risk { "high" } else { "low" },
            this_dp.value,
            ref_dp
        );

        Some(risk)
    }

    fn calculate_bedroom(ctx: &StateCalculationContext) -> Option<bool> {
        let id = RiskOfMould::Bedroom;
        let margin = ctx.get(DewPointMargin::BedroomCorner)?.value;
        let exposure = ctx.get(MoistureExposure::BedroomCorner)?.value;
        let since = t!(now) - Duration::hours(SUSTAINED_HOURS);
        let margins = ctx.all_since(DewPointMargin::BedroomCorner, since)?;
        let short_history = margins.prev_or_at(since).is_none();
        ctx.trace(id, "margin_k", margin);
        ctx.trace(id, "exposure_hours", exposure.as_hours_f64());
        ctx.trace(id, "sustained_hours", SUSTAINED_HOURS as f64);
        ctx.trace(id, "recovered_margin_k", RECOVERED_MARGIN);
        ctx.trace(id, "short_history", f64::from(short_history));
        Some(bedroom_risk(margin, exposure, short_history))
    }

    fn get_reference_dewpoint(id: RiskOfMould, ctx: &StateCalculationContext) -> Option<DegreeCelsius> {
        let ref_dewpoints = match id {
            RiskOfMould::Bathroom => vec![
                DewPoint::Room(Room::LivingRoom),
                DewPoint::Room(Room::RoomOfRequirements),
            ],
            RiskOfMould::Bedroom => return None,
        };

        let mut ref_sum: f64 = 0.0;
        let ref_len = ref_dewpoints.len();
        for ref_dp in ref_dewpoints.into_iter() {
            let range = DateTimeRange::new(t!(3 hours ago), t!(now));
            let df = ctx.all_since(ref_dp, *range.start())?;
            ref_sum += df.weighted_aged_mean(t!(2 hours), LinearInterpolator);
        }

        let ref_mean = ref_sum / ref_len as f64;

        Some(DegreeCelsius(ref_mean))
    }
}

fn bedroom_risk(margin: DegreeCelsius, exposure: Duration, short_history: bool) -> bool {
    // Until a full intervention interval is observable, don't assume the
    // unrecorded part was dry. Condensation always warrants immediate action.
    margin <= DegreeCelsius(0.0)
        || (short_history && margin < AT_RISK_MARGIN)
        || (exposure >= Duration::hours(SUSTAINED_HOURS) && margin < RECOVERED_MARGIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_brief_dips_but_not_condensation() {
        assert!(!bedroom_risk(DegreeCelsius(2.5), t!(20 minutes), false));
        assert!(bedroom_risk(DegreeCelsius(0.0), Duration::zero(), false));
    }

    #[test]
    fn wet_night_allows_morning_drying_until_the_corner_recovers() {
        assert!(bedroom_risk(DegreeCelsius(2.5), t!(10 hours), false));
        assert!(bedroom_risk(DegreeCelsius(3.4), t!(10 hours), false));
        assert!(!bedroom_risk(DegreeCelsius(4.5), t!(10 hours), false));
    }

    #[test]
    fn startup_protects_a_wet_corner_but_does_not_assume_exposure() {
        assert!(bedroom_risk(DegreeCelsius(2.5), Duration::zero(), true));
        assert!(!bedroom_risk(DegreeCelsius(3.4), Duration::zero(), true));
    }
}
