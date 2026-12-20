use super::*;
use crate::core::timeseries::interpolate::{LastSeenInterpolator, LinearInterpolator};
use crate::core::unit::DegreeCelsius;

fn at(minute: i64) -> DateTime {
    DateTime::from_static_iso("2026-01-01T12:00:00Z") + Duration::minutes(minute)
}

fn point(minute: i64, value: f64) -> DataPoint<DegreeCelsius> {
    DataPoint::new(DegreeCelsius(value), at(minute))
}

fn points(df: &DataFrame<DegreeCelsius>) -> Vec<(DateTime, f64)> {
    df.iter().map(|dp| (dp.timestamp, dp.value.0)).collect()
}

#[test]
fn construction_keeps_last_at_each_timestamp_but_preserves_repeated_values() {
    let df = DataFrame::new([point(2, 1.), point(1, 2.), point(2, 3.), point(2, 2.)]);
    assert_eq!(points(&df), [(at(1), 2.), (at(2), 2.)]);
}

#[test]
fn insert_compares_with_strict_predecessor_before_replacing_or_appending() {
    let mut df = DataFrame::empty();
    df.insert(point(3, 3.));
    df.insert(point(1, 1.));
    df.insert(point(2, 2.));
    df.insert(point(2, 1.));
    df.insert(point(3, 4.));
    df.insert(point(4, 4.));
    assert_eq!(points(&df), [(at(1), 1.), (at(2), 2.), (at(3), 4.)]);
    assert_eq!(df.prev(at(2)).map(|dp| dp.timestamp), Some(at(1)));
    assert_eq!(df.next(at(2)).map(|dp| dp.timestamp), Some(at(2)));
}

#[test]
fn ranges_keep_the_point_active_at_start_and_include_the_end() {
    let mut df = DataFrame::new([point(1, 1.), point(3, 3.), point(5, 5.)]);
    let range = |start, end| df.get_since_plus_one_until(DateTimeRange::new(at(start), at(end)));
    assert!(range(-1, 0).is_empty());
    assert_eq!(points(&range(2, 3)), [(at(1), 1.), (at(3), 3.)]);
    assert_eq!(points(&range(3, 3)), [(at(3), 3.)]);
    assert_eq!(points(&df.get_since_plus_one(at(6))), [(at(5), 5.)]);
    df.remove_before_keep_one_more(at(4));
    assert_eq!(points(&df), [(at(3), 3.), (at(5), 5.)]);
}

#[test]
fn retain_range_inserts_both_interpolated_boundaries() {
    let df = DataFrame::new([point(0, 0.), point(4, 4.)]);
    let retained = df.retain_range(&DateTimeRange::new(at(1), at(3)), LinearInterpolator, LastSeenInterpolator);
    assert_eq!(points(&retained), [(at(1), 1.), (at(3), 1.)]);
}

#[test]
fn change_uses_distinct_points_and_measures_from_the_last_sample() {
    let df = DataFrame::new([point(0, 0.), point(3, 1.), point(4, 4.), point(8, 9.)]);
    let rate = |minutes| {
        df.change_at(at(6), Duration::minutes(minutes))
            .map(|v| v.per_minute().0)
    };
    assert_eq!(rate(-1), Some(3.));
    assert_eq!(rate(0), Some(3.));
    assert_eq!(rate(2), Some(1.));
    assert_eq!(rate(4), Some(1.));
    assert_eq!(rate(5), None);
}

#[tokio::test]
async fn reduction_merges_shared_timestamps_and_now_in_order() {
    at(2)
        .eval_timeshifted(async {
            let a = DataFrame::new([point(0, 1.), point(3, 4.)]);
            let b = DataFrame::new([point(1, 2.), point(3, 5.)]);
            let sum =
                DataFrame::by_reducing2((&a, LinearInterpolator), (&b, LastSeenInterpolator), |a, b| a.value + b.value);
            assert_eq!(points(&sum), [(at(1), 4.), (at(2), 5.), (at(3), 9.)]);
        })
        .await;
}
