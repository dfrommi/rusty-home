use crate::{
    core::{
        time::{DateTime, Duration},
        timeseries::{DataFrame, DataPoint, interpolate::Interpolator},
        unit::{Probability, p},
    },
    t,
};

pub trait DataFrameStatsExt<T: Clone> {
    fn weighted_aged_sum(&self, tau: Duration, interpolator: impl Interpolator<T>) -> f64;
    fn weighted_aged_mean(&self, tau: Duration, interpolator: impl Interpolator<T>) -> f64;
    #[cfg(test)]
    fn average(&self) -> f64;
}

impl<T> DataFrameStatsExt<T> for DataFrame<T>
where
    T: Into<f64> + Clone,
{
    fn weighted_aged_sum(&self, tau: Duration, interpolator: impl Interpolator<T>) -> f64 {
        //scale integral to hours
        age_weighted_sum_and_count(self, tau, interpolator).0 / 3600.0
    }

    fn weighted_aged_mean(&self, tau: Duration, interpolator: impl Interpolator<T>) -> f64 {
        let (sum, total_weight) = age_weighted_sum_and_count(self, tau, interpolator);
        if total_weight != 0.0 { sum / total_weight } else { 0.0 }
    }

    #[cfg(test)]
    fn average(&self) -> f64 {
        let (sum, weight) = integrate(self, |start, end| {
            let a: f64 = start.value.clone().into();
            let b: f64 = end.value.clone().into();
            let seconds = end.timestamp.elapsed_since(start.timestamp).as_secs_f64();
            (seconds * (a + b) / 2.0, seconds)
        });
        if weight != 0.0 { sum / weight } else { 0.0 }
    }
}

// Accumulate each interval's contribution and weight, holding the last value until now.
fn integrate<T: Clone>(df: &DataFrame<T>, interval: impl Fn(&DataPoint<T>, &DataPoint<T>) -> (f64, f64)) -> (f64, f64) {
    let mut points = df.iter().peekable();
    let mut sum = 0.0;
    let mut weight = 0.0;
    while let Some(start) = points.next() {
        let end = match points.peek() {
            Some(next) => *next,
            None => &DataPoint::new(start.value.clone(), t!(now)),
        };
        let (value, w) = interval(start, end);
        sum += value;
        weight += w;
    }
    (sum, weight)
}

fn age_weighted_sum_and_count<T>(df: &DataFrame<T>, tau: Duration, interpolator: impl Interpolator<T>) -> (f64, f64)
where
    T: Into<f64> + Clone,
{
    let tau = tau.as_secs_f64();
    integrate(df, |start, end| {
        assert!(start.timestamp <= end.timestamp);
        let weight = tau * (exp_decay_since(end.timestamp, tau) - exp_decay_since(start.timestamp, tau));
        let midpoint = DateTime::midpoint(&start.timestamp, &end.timestamp);
        let value: f64 = interpolator
            .interpolate(midpoint, start, end)
            .unwrap_or_else(|_| start.value.clone())
            .into();
        (value * weight, weight)
    })
}

pub fn round_to_one_decimal<T: Into<f64> + From<f64>>(x: T) -> T {
    let x: f64 = x.into();
    ((x * 10.0).round() / 10.0).into()
}

fn sigmoid<T: Into<f64>>(x: T) -> Probability {
    let x: f64 = x.into();
    p(1.0 / (1.0 + (-x).exp()))
}

//inverse of sigmoid: sigmoid(logit(p)) = p
//use for prior of sigmoid functions
fn logit(p: Probability) -> f64 {
    let p: f64 = f64::from(p).clamp(1e-9, 1.0 - 1e-9); //avoid NaN
    (p / (1.0 - p)).ln()
}

fn exp_decay_since(ts: DateTime, tau: f64) -> f64 {
    let dt = ts.elapsed().as_secs_f64();
    (-dt / tau).exp()
}

//higher values lead to higher probability
#[derive(Debug)]
pub struct Sigmoid<T>
where
    T: Into<f64> + From<f64>,
{
    center: f64,
    k: f64,
    _marker: std::marker::PhantomData<T>,
}

impl<T> Sigmoid<T>
where
    T: Into<f64> + From<f64>,
{
    #[cfg(test)]
    pub fn from_example(c1: (Probability, T), c2: (Probability, T)) -> Self {
        let x1: f64 = c1.1.into();
        let x2: f64 = c2.1.into();

        let center = (x1 + x2) / 2.0;
        let k = (x1 - x2) / (logit(c1.0) - logit(c2.0));

        Self {
            center,
            k,
            _marker: std::marker::PhantomData,
        }
    }

    pub fn around(center: T, width_p80: T) -> Self {
        let center: f64 = center.into();
        let width: f64 = width_p80.into();
        let k = width / (logit(p(0.9)) - logit(p(0.1)));

        Self {
            center,
            k,
            _marker: std::marker::PhantomData,
        }
    }

    pub fn eval(&self, x: T) -> Probability {
        let x: f64 = x.into();
        sigmoid((x - self.center) / self.k)
    }

    #[cfg(test)]
    pub fn inverse(&self, p: Probability) -> T {
        let x = self.k * logit(p) + self.center;
        T::from(x)
    }
}

impl<T> Default for Sigmoid<T>
where
    T: Into<f64> + From<f64>,
{
    fn default() -> Self {
        Self {
            center: 0.0,
            k: 1.0,
            _marker: std::marker::PhantomData,
        }
    }
}

// values in range [-1, 1]
// - `x = center` → 0
// - `x < center` → negative
// - `x > center` → positive
pub struct Tanh<T>
where
    T: Into<f64> + From<f64>,
{
    center: f64,
    scale: f64,
    _marker: std::marker::PhantomData<T>,
}

impl<T> Tanh<T>
where
    T: Into<f64> + From<f64>,
{
    pub fn new(center: T, scale: f64) -> Self {
        Self {
            center: center.into(),
            scale,
            _marker: std::marker::PhantomData,
        }
    }

    pub fn eval(&self, x: T) -> f64 {
        let x: f64 = x.into();
        ((x - self.center) * self.scale).tanh()
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        core::{
            timeseries::{
                DataPoint,
                interpolate::{LastSeenInterpolator, LinearInterpolator},
            },
            unit::Percent,
        },
        t,
    };

    use super::*;

    #[test]
    fn test_sigmoid_logit_relation() {
        assert_eq!(sigmoid(logit(p(0.8))), p(0.8));
    }

    #[test]
    fn test_sigmoid_default_inverse() {
        let sigmoid = Sigmoid::default();
        assert_approx(sigmoid.eval(0.0), 0.5);
        assert_approx(sigmoid.inverse(p(0.5)), 0.0);
    }

    #[test]
    fn test_sigmoid_inverse() {
        let sigmoid = Sigmoid::from_example((p(0.9), 40.0), (p(0.1), 10.0));
        assert_approx(sigmoid.inverse(sigmoid.eval(40.0)), 40.0);
        assert_approx(sigmoid.inverse(sigmoid.eval(30.0)), 30.0);
        assert_approx(sigmoid.inverse(sigmoid.eval(20.0)), 20.0);
    }

    #[test]
    fn test_sigmoid_mapping() {
        let sigmoid = Sigmoid::from_example((p(0.9), 80.0), (p(0.1), 20.0));
        assert_approx(sigmoid.eval(80.0), 0.9);
        assert_approx(sigmoid.eval(20.0), 0.1);
        assert_approx(sigmoid.eval(50.0), 0.5);
    }

    #[test]
    fn test_sigmoid_around() {
        let sigmoid = Sigmoid::around(50.0, 80.0);

        assert_approx(sigmoid.eval(90.0), 0.9);
        assert_approx(sigmoid.eval(10.0), 0.1);
        assert_approx(sigmoid.eval(50.0), 0.5);
    }

    fn assert_approx<S: Into<f64>, T: Into<f64>>(actual: S, expected: T) {
        let actual: f64 = actual.into();
        let expected: f64 = expected.into();
        let diff = (actual - expected).abs();
        assert!(diff < 1e-6, "Expected {} to be approx. {}", actual, expected,);
    }

    #[test]
    fn test_average() {
        let now = t!(now);
        let df = DataFrame::new(vec![
            DataPoint::new(10.0, now - t!(20 minutes)),
            DataPoint::new(20.0, now - t!(10 minutes)),
            DataPoint::new(30.0, now - t!(15 seconds)),
        ]);

        let avg = df.average();
        //Last segment is expanded to now at the end of average calculation
        assert!((20.0..20.1).contains(&avg), "Expected average to be around 20.0, got {}", avg);
    }

    #[test]
    fn test_weighted_aged_mean() {
        let df = DataFrame::new(vec![
            DataPoint::new(Percent(10.0), t!(30 minutes ago)),
            DataPoint::new(Percent(20.0), t!(20 minutes ago)),
            DataPoint::new(Percent(30.0), t!(10 minutes ago)),
        ]);

        let wam = df.weighted_aged_mean(t!(15 minutes), LastSeenInterpolator);
        assert!(wam > 20.0 && wam < 25.0);
    }

    #[test]
    fn test_weighted_aged_sum() {
        let df = DataFrame::new(vec![
            DataPoint::new(Percent(10.0), t!(60 minutes ago)),
            DataPoint::new(Percent(20.0), t!(40 minutes ago)),
            DataPoint::new(Percent(30.0), t!(20 minutes ago)),
        ]);

        let was = df.weighted_aged_sum(t!(30 minutes), LinearInterpolator);
        assert!(was > 10.0 && was < 12.0);
    }

    #[test]
    fn test_round_to_one_decimal() {
        assert_eq!(round_to_one_decimal(1.234), 1.2);
        assert_eq!(round_to_one_decimal(1.25), 1.3);
        assert_eq!(round_to_one_decimal(1.0), 1.0);

        //0.3999999999999986
        let rounding_error = 19.0 - 18.6;
        assert!(rounding_error != 0.4);
        assert_eq!(round_to_one_decimal(rounding_error), 0.4);
    }
}
