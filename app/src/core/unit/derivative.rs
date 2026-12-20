use crate::{
    core::{time::Duration, timeseries::DataPoint},
    t,
};

#[derive(Debug, Clone, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
pub struct RateOfChange<T> {
    per_hour: T,
}

impl<T: Clone + std::ops::Mul<f64, Output = T>> RateOfChange<T> {
    pub fn new(delta: T, duration: Duration) -> Self {
        let factor = if duration < t!(1 seconds) {
            0.0
        } else {
            t!(1 hours).as_secs_f64() / duration.as_secs_f64()
        };
        Self {
            per_hour: delta * factor,
        }
    }

    pub fn from_dps(dp1: &DataPoint<T>, dp2: &DataPoint<T>) -> Self
    where
        T: std::ops::Sub<Output = T>,
    {
        let (prev, next) = if dp1.timestamp <= dp2.timestamp {
            (dp1, dp2)
        } else {
            (dp2, dp1)
        };
        Self::new(
            next.value.clone() - prev.value.clone(),
            next.timestamp.elapsed_since(prev.timestamp),
        )
    }

    pub fn per_hour(&self) -> T {
        self.per_hour.clone()
    }

    pub fn per_minute(&self) -> T {
        self.per(t!(1 minutes))
    }

    pub fn per(&self, duration: Duration) -> T {
        self.per_hour.clone() * duration.as_hours_f64()
    }
}

impl<T: std::fmt::Display> std::fmt::Display for RateOfChange<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/h", self.per_hour)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equivalent_intervals_have_one_hourly_representation() -> serde_json::Result<()> {
        let rate = RateOfChange::new(0.11, t!(528 seconds));
        assert_eq!(rate, RateOfChange::new(0.75, t!(1 hours)));
        assert_eq!(rate.per(t!(15 minutes)), 0.1875);
        let json = serde_json::to_string(&rate)?;
        assert_eq!(json, r#"{"per_hour":0.75}"#);
        assert_eq!(serde_json::from_str::<RateOfChange<f64>>(&json)?, rate);
        Ok(())
    }

    #[test]
    fn ignores_intervals_shorter_than_one_second() {
        assert_eq!(RateOfChange::new(1.0, Duration::millis(999)).per_hour(), 0.0);
        assert_eq!(RateOfChange::new(1.0, t!(1 seconds)).per_hour(), 3600.0);
    }
}
