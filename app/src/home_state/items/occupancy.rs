use crate::core::{
    math::Sigmoid,
    timeseries::{DataFrame, interpolate::LastSeenInterpolator},
};

use super::*;

use crate::core::math::DataFrameStatsExt as _;
use crate::core::time::DateTimeRange;
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum Occupancy {
    LivingRoomCouch,
    LivingRoomCouchShort,
    RoomOfRequirementsDesk,
}

pub struct OccupancyStateProvider;

impl DerivedStateProvider<Occupancy, Probability> for OccupancyStateProvider {
    fn calculate_current(&self, id: Occupancy, ctx: &StateCalculationContext) -> Option<Probability> {
        let since = t!(1 hours ago);
        let presence = match id {
            Occupancy::LivingRoomCouch | Occupancy::LivingRoomCouchShort => {
                ctx.all_since(Presence::LivingRoomCouch, since)?
            }
            Occupancy::RoomOfRequirementsDesk => ctx.all_since(IsRunning::RoomOfRequirementsMonitor, since)?,
        };
        id.calculate(presence)
    }
}

impl Occupancy {
    fn calculate(self, presence: DataFrame<bool>) -> Option<Probability> {
        // Fit offline with analysis/occupancy/calibrate.py.
        let (prior, weight, tau) = match self {
            Self::LivingRoomCouch | Self::RoomOfRequirementsDesk => {
                (-1.7968470630447446, 8.635109947226839, t!(30 minutes))
            }
            Self::LivingRoomCouchShort => (-2.5507124246455235, 97.5596255787969, t!(4 minutes)),
        };
        let presence = presence.retain_range(
            &DateTimeRange::since(t!(1 hours ago)),
            LastSeenInterpolator,
            LastSeenInterpolator,
        );

        if presence.is_empty() {
            return None;
        }

        let hours = presence.weighted_aged_sum(tau, LastSeenInterpolator);
        Some(Sigmoid::default().eval(prior + weight * hours))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{time::DateTime, timeseries::DataPoint};

    #[tokio::test]
    async fn sustained_presence_and_absence_are_distinct_from_missing_data() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                for id in [
                    Occupancy::LivingRoomCouch,
                    Occupancy::RoomOfRequirementsDesk,
                    Occupancy::LivingRoomCouchShort,
                ] {
                    let sustained = |value| DataFrame::new([DataPoint::new(value, t!(1 hours ago))]);
                    assert!(id.calculate(DataFrame::empty()).is_none());
                    assert!(id.calculate(sustained(true)).unwrap().factor() > 0.85);
                    assert!(id.calculate(sustained(false)).unwrap().factor() < 0.15);
                }
            })
            .await;
    }

    #[tokio::test]
    async fn short_model_responds_more_to_recent_presence_and_forgets_old_presence() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let recent = DataFrame::new([
                    DataPoint::new(false, t!(1 hours ago)),
                    DataPoint::new(true, t!(3 minutes ago)),
                ]);
                let old = DataFrame::new([
                    DataPoint::new(true, t!(1 hours ago)),
                    DataPoint::new(false, t!(10 minutes ago)),
                ]);
                let short = Occupancy::LivingRoomCouchShort;
                let long = Occupancy::LivingRoomCouch;
                let estimate = short.calculate(recent.clone()).unwrap().factor();
                assert!((0.70..0.72).contains(&estimate));
                assert!(estimate > long.calculate(recent).unwrap().factor());
                assert!(short.calculate(old.clone()).unwrap().factor() < long.calculate(old).unwrap().factor());
            })
            .await;
    }
}
