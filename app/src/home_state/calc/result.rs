use crate::{
    core::{
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
    },
    home_state::{HomeStateId, HomeStateValue},
    t,
};
use std::collections::HashMap;

pub struct StateCalculationResult {
    start_time: DateTime,
    data: HashMap<HomeStateId, DataFrame<HomeStateValue>>,
}

impl Default for StateCalculationResult {
    fn default() -> Self {
        Self::new(t!(now), HashMap::new())
    }
}

impl std::fmt::Debug for StateCalculationResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateCalculationResult")
            .field("start_time", &self.start_time)
            .field("data_keys", &self.data.keys().collect::<Vec<&HomeStateId>>())
            .finish()
    }
}

impl StateCalculationResult {
    pub fn new(start_time: DateTime, data: HashMap<HomeStateId, DataFrame<HomeStateValue>>) -> Self {
        Self { start_time, data }
    }

    pub(super) fn commit(
        mut self,
        start_time: DateTime,
        cutoff: DateTime,
        points: Vec<(HomeStateId, Option<DataPoint<HomeStateValue>>)>,
    ) -> Self {
        self.start_time = start_time;
        for (id, point) in points {
            let frame = self.data.entry(id).or_default();
            frame.remove_before_keep_one_more(cutoff);
            if let Some(point) = point {
                frame.insert(point);
            }
            if frame.is_empty() {
                self.data.remove(&id);
                tracing::warn!("Home state value for {:?} could not be calculated", id);
            }
        }
        self
    }

    pub fn timestamp(&self) -> DateTime {
        self.start_time
    }

    pub(super) fn latest_points(&self) -> HashMap<HomeStateId, DataPoint<HomeStateValue>> {
        self.data
            .iter()
            .filter_map(|(&id, frame)| frame.last().map(|point| (id, point.clone())))
            .collect()
    }

    pub fn get_latest(&self, id: HomeStateId) -> Option<DataPoint<HomeStateValue>> {
        self.data.get(&id).and_then(|df| df.last().cloned())
    }

    pub fn data_frame(&self, id: HomeStateId, since: DateTime) -> Option<DataFrame<HomeStateValue>> {
        self.data.get(&id).map(|df| df.get_since_plus_one(since))
    }
}
