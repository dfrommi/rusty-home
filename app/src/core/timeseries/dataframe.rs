use crate::{
    core::{
        time::{DateTime, DateTimeRange, Duration},
        timeseries::interpolate::Interpolator,
        unit::RateOfChange,
    },
    t,
};

use super::DataPoint;

#[derive(Debug, Clone)]
pub struct DataFrame<T: Clone> {
    // Strictly increasing timestamps. Equal values are allowed in bulk input.
    data: Vec<DataPoint<T>>,
}

impl<T: Clone> DataFrame<T> {
    pub fn empty() -> Self {
        Self { data: Vec::new() }
    }

    pub fn new(values: impl IntoIterator<Item = DataPoint<T>>) -> Self {
        let mut data: Vec<_> = values.into_iter().collect();
        if data.is_sorted_by(|a, b| a.timestamp < b.timestamp) {
            return Self { data };
        }
        data.sort_by_key(|dp| dp.timestamp);
        // Stable ordering makes the last input at each timestamp win.
        data.dedup_by(|later, earlier| {
            if later.timestamp != earlier.timestamp {
                return false;
            }
            std::mem::swap(earlier, later);
            true
        });
        Self { data }
    }

    pub fn by_reducing2<A, B>(
        data1: (&DataFrame<A>, impl Interpolator<A>),
        data2: (&DataFrame<B>, impl Interpolator<B>),
        f: impl Fn(&DataPoint<A>, &DataPoint<B>) -> T,
    ) -> Self
    where
        A: Clone,
        B: Clone,
    {
        let (df1, interp1) = data1;
        let (df2, interp2) = data2;

        let mut left = df1.iter_dt().peekable();
        let mut right = df2.iter_dt().peekable();
        let mut now = Some(t!(now));
        let mut data = Vec::new();

        // Merge both ordered inputs and now, consuming coincident timestamps together.
        while let Some(dt) = [left.peek().copied(), right.peek().copied(), now]
            .into_iter()
            .flatten()
            .min()
        {
            left.next_if_eq(&dt);
            right.next_if_eq(&dt);
            if now == Some(dt) {
                now = None;
            }
            let value1 = interp1.interpolate_df(dt, df1);
            let value2 = interp2.interpolate_df(dt, df2);

            if let (Some(value1), Some(value2)) = (value1, value2) {
                let new_value = f(&DataPoint::new(value1, dt), &DataPoint::new(value2, dt));
                data.push(DataPoint::new(new_value, dt));
            }
        }

        Self { data }
    }

    pub fn retain_range(
        mut self,
        range: &DateTimeRange,
        start_interpolator: impl Interpolator<T>,
        end_interpolator: impl Interpolator<T>,
    ) -> Self {
        let start = *range.start();
        let end = *range.end();

        if let Err(index) = self.data.binary_search_by_key(&start, |dp| dp.timestamp)
            && let Some(value) = start_interpolator.interpolate_df(start, &self)
        {
            self.data.insert(index, DataPoint::new(value, start));
        }
        if let Err(index) = self.data.binary_search_by_key(&end, |dp| dp.timestamp)
            && let Some(value) = end_interpolator.interpolate_df(end, &self)
        {
            self.data.insert(index, DataPoint::new(value, end));
        }
        self.data.truncate(self.upper_bound(end));
        self.data.drain(..self.lower_bound(start));
        self
    }

    fn lower_bound(&self, at: DateTime) -> usize {
        self.data.partition_point(|dp| dp.timestamp < at)
    }

    fn upper_bound(&self, at: DateTime) -> usize {
        self.data.partition_point(|dp| dp.timestamp <= at)
    }

    fn history_start(&self, since: DateTime) -> usize {
        self.upper_bound(since).saturating_sub(1)
    }

    pub fn get_since_plus_one(&self, since: DateTime) -> Self {
        let history = &self.data[self.history_start(since)..];
        // Home-state calculation appends the current point after copying the history.
        let mut data = Vec::with_capacity(history.len() + 1);
        data.extend_from_slice(history);
        Self { data }
    }

    pub fn get_since_plus_one_until(&self, range: DateTimeRange) -> Self {
        let start = self.history_start(*range.start());
        let end = self.upper_bound(*range.end());
        Self {
            data: self.data[start..end].to_vec(),
        }
    }

    pub fn remove_before_keep_one_more(&mut self, before: DateTime) {
        if self.data.get(1).is_some_and(|dp| dp.timestamp <= before) {
            self.data.drain(..self.history_start(before));
        }
    }

    pub fn map<U: Clone>(&self, f: impl Fn(&DataPoint<T>) -> U) -> DataFrame<U> {
        DataFrame {
            data: self.data.iter().map(|dp| dp.with(f(dp))).collect(),
        }
    }

    pub fn latest_where(&self, predicate: impl Fn(&DataPoint<T>) -> bool) -> Option<&DataPoint<T>> {
        self.data.iter().rev().find(|dp| predicate(dp))
    }

    pub fn any(&self, predicate: impl Fn(&DataPoint<T>) -> bool) -> bool {
        self.data.iter().rev().any(predicate)
    }

    pub fn fulfilled_since(&self, predicate: impl Fn(&DataPoint<T>) -> bool) -> Option<DateTime> {
        self.data
            .iter()
            .rev()
            .take_while(|dp| predicate(dp))
            .last()
            .map(|dp| dp.timestamp)
    }

    pub fn insert(&mut self, dp: DataPoint<T>)
    where
        T: PartialEq,
    {
        if let Some(last) = self.last()
            && dp.timestamp > last.timestamp
        {
            if last.value != dp.value {
                self.data.push(dp);
            }
            return;
        }

        let index = self.lower_bound(dp.timestamp);
        if self.data[..index].last().is_some_and(|prev| prev.value == dp.value) {
            return;
        }
        if let Some(existing) = self.data.get_mut(index)
            && existing.timestamp == dp.timestamp
        {
            *existing = dp;
        } else {
            self.data.insert(index, dp);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn non_empty(self) -> Option<Self> {
        if self.is_empty() { None } else { Some(self) }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn first(&self) -> Option<&DataPoint<T>> {
        self.data.first()
    }

    pub fn last(&self) -> Option<&DataPoint<T>> {
        self.data.last()
    }

    pub fn last2(&self) -> Option<(&DataPoint<T>, &DataPoint<T>)> {
        let mut iter = self.data.iter().rev();
        let last = iter.next()?;
        let second_last = iter.next()?;
        Some((second_last, last))
    }

    pub fn last_change(&self, min_duration: Duration) -> Option<RateOfChange<T>>
    where
        T: std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T> + Clone,
    {
        self.change_at(t!(now), min_duration)
    }

    pub fn change_at(&self, at: DateTime, min_duration: Duration) -> Option<RateOfChange<T>>
    where
        T: std::ops::Sub<Output = T> + std::ops::Mul<f64, Output = T> + Clone,
    {
        let (last, earlier) = self.data[..self.upper_bound(at)].split_last()?;
        let end = earlier.partition_point(|dp| last.timestamp.elapsed_since(dp.timestamp) >= min_duration);
        Some(RateOfChange::from_dps(earlier[..end].last()?, last))
    }

    pub fn at(&self, at: DateTime, interpolator: impl Interpolator<T>) -> Option<DataPoint<T>> {
        if let Some(dp) = self.next(at).filter(|dp| dp.timestamp == at) {
            Some(dp.clone())
        } else {
            interpolator
                .interpolate_df(at, self)
                .map(|value| DataPoint::new(value, at))
        }
    }

    pub fn prev_or_at(&self, at: DateTime) -> Option<&DataPoint<T>> {
        self.data[..self.upper_bound(at)].last()
    }

    pub fn prev(&self, at: DateTime) -> Option<&DataPoint<T>> {
        self.data[..self.lower_bound(at)].last()
    }

    pub fn next(&self, at: DateTime) -> Option<&DataPoint<T>> {
        self.data.get(self.lower_bound(at))
    }

    pub fn with_duration_until_next_dp(&self) -> Vec<DataPoint<(T, Duration)>> {
        self.pairs()
            .map(|(current, next)| {
                let end = next.map_or_else(|| t!(now), |n| n.timestamp);
                current.with((current.value.clone(), end.elapsed_since(current.timestamp)))
            })
            .collect()
    }

    fn pairs(&self) -> impl Iterator<Item = (&DataPoint<T>, Option<&DataPoint<T>>)> {
        self.data
            .iter()
            .enumerate()
            .map(|(i, point)| (point, self.data.get(i + 1)))
    }

    pub fn current_and_next(&self) -> Vec<(&DataPoint<T>, Option<&DataPoint<T>>)> {
        self.pairs().collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &DataPoint<T>> {
        self.data.iter()
    }

    pub fn iter_dt(&self) -> impl Iterator<Item = DateTime> + '_ {
        self.data.iter().map(|dp| dp.timestamp)
    }
}

impl<T: Clone> IntoIterator for DataFrame<T> {
    type Item = DataPoint<T>;
    type IntoIter = std::vec::IntoIter<DataPoint<T>>;

    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}

impl<T, U> From<&DataFrame<T>> for DataFrame<U>
where
    T: Clone + Into<U>,
    U: Clone,
{
    fn from(val: &DataFrame<T>) -> Self {
        val.map(|dp| dp.value.clone().into())
    }
}

impl<T> Default for DataFrame<T>
where
    T: Clone,
{
    fn default() -> Self {
        Self::empty()
    }
}

#[cfg(test)]
mod tests;
