use crate::{
    core::{
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
    },
    home_state::{HomeStateId, HomeStateValue},
    t,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone)]
pub struct StateCalculationResult {
    start_time: DateTime,
    data: Arc<HashMap<HomeStateId, DataFrame<HomeStateValue>>>,
}

impl Default for StateCalculationResult {
    fn default() -> Self {
        StateCalculationResult {
            start_time: t!(now),
            data: Arc::new(HashMap::new()),
        }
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
        StateCalculationResult {
            start_time,
            data: Arc::new(data),
        }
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
