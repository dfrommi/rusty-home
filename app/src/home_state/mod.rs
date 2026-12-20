mod calc;
mod items;
mod persistence;

use anyhow::Context;

pub use calc::{StateCalculationResult, StateSnapshot};
use infrastructure::{EventEmitter, EventListener};
pub use items::*;
use std::sync::{Arc, Mutex};

use crate::core::time::{DateTime, Duration};
use crate::core::{timeseries::DataPoint, unit::DegreeCelsius};
use crate::device_state::DeviceStateClient;
use crate::home_state::calc::{bootstrap_context, calculate_next_result};
use crate::trigger::{TriggerClient, TriggerEvent};

#[derive(Clone, Default)]
pub struct HomeStateClient {
    latest: Arc<Mutex<Option<StateSnapshot>>>,
}

impl HomeStateClient {
    #[cfg(test)]
    pub fn with_snapshot(snapshot: StateSnapshot) -> Self {
        Self {
            latest: Arc::new(Mutex::new(Some(snapshot))),
        }
    }

    pub fn snapshot(&self) -> Option<StateSnapshot> {
        self.latest.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

#[derive(Clone)]
pub struct SnapshotUpdated;

pub struct HomeStateModule {
    history: persistence::HomeStateHistory,
    duration: Duration,
    device_state: DeviceStateClient,
    trigger_client: TriggerClient,
    device_state_rx: EventListener<()>,
    trigger_rx: EventListener<TriggerEvent>,
    client: HomeStateClient,
    snapshots: EventEmitter<SnapshotUpdated>,
    updates: EventEmitter<DataPoint<HomeStateValue>>,
    changes: EventEmitter<HomeStateValue>,
    temperatures: EventEmitter<(Temperature, DegreeCelsius)>,
}

impl HomeStateModule {
    pub fn new(
        db: infrastructure::SQLiteDatabase,
        duration: Duration,
        device_state_rx: EventListener<()>,
        trigger_rx: EventListener<TriggerEvent>,
        trigger_client: TriggerClient,
        device_state: DeviceStateClient,
        snapshots: EventEmitter<SnapshotUpdated>,
        updates: EventEmitter<DataPoint<HomeStateValue>>,
        changes: EventEmitter<HomeStateValue>,
        temperatures: EventEmitter<(Temperature, DegreeCelsius)>,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            history: persistence::HomeStateHistory::new(db)?,
            duration,
            device_state,
            trigger_client,
            device_state_rx,
            trigger_rx,
            client: HomeStateClient::default(),
            snapshots,
            updates,
            changes,
            temperatures,
        })
    }

    pub fn client(&self) -> HomeStateClient {
        self.client.clone()
    }

    pub async fn bootstrap(&mut self) -> anyhow::Result<StateCalculationResult> {
        tracing::info!("Starting bootstrap of home state context");
        let state_result =
            bootstrap_context(self.duration.clone(), self.device_state.clone(), self.trigger_client.clone())
                .await
                .context("Failed to bootstrap home state context")?;

        tracing::info!("Calculating initial home state context");
        Ok(self.update_context(state_result))
    }

    pub async fn run(mut self, mut state_result: StateCalculationResult) {
        use tokio::time::{self, Duration, Instant};

        tracing::info!("Completed bootstrap of home state context");

        let scheduled_duration = Duration::from_secs(30);
        let debounce_duration = Duration::from_millis(50);
        let debounce_sleeper = time::sleep(scheduled_duration);
        tokio::pin!(debounce_sleeper);

        loop {
            // Only race cancellation-safe receives and the same pinned timer.
            tokio::select! {
                event = self.device_state_rx.recv() => {
                    if event.is_none() { return; }
                    debounce_sleeper.as_mut().reset(Instant::now() + debounce_duration);
                    continue;
                }
                event = self.trigger_rx.recv() => {
                    if event.is_none() { return; }
                }
                () = &mut debounce_sleeper => {}
            }

            state_result = self.update_context(state_result);
            debounce_sleeper.as_mut().reset(Instant::now() + scheduled_duration);
        }
    }

    #[tracing::instrument(skip_all)]
    fn update_context(&mut self, old_result: StateCalculationResult) -> StateCalculationResult {
        tracing::trace!("Updating home state context");

        // The last bootstrap step has no published snapshot yet.
        let previous = self
            .client
            .snapshot()
            .unwrap_or_else(|| StateSnapshot::new(&old_result));
        let duration = self.duration.clone();
        let device_state = self.device_state.clone();
        let trigger_client = self.trigger_client.clone();
        let new_result = {
            let _span = tracing::trace_span!("calculate_next_result", parallel = !DateTime::is_shifted()).entered();
            calculate_next_result(duration, old_result, device_state, trigger_client)
        };

        let snapshot = StateSnapshot::new(&new_result);
        self.emit_events(&snapshot, &previous);
        self.history.record(&snapshot);

        tracing::trace!("Completed update of home state context");

        new_result
    }

    #[tracing::instrument(skip_all)]
    fn emit_events(&self, new_snapshot: &StateSnapshot, previous: &StateSnapshot) {
        *self.client.latest.lock().unwrap_or_else(|e| e.into_inner()) = Some(new_snapshot.clone());

        for state in HomeStateId::variants() {
            if let Some(data_point) = new_snapshot.get(state) {
                self.updates.send(data_point.clone());

                if previous
                    .get(state)
                    .is_none_or(|previous| previous.value != data_point.value)
                {
                    if let HomeStateValue::Temperature(id @ Temperature::Room(_), value) = &data_point.value {
                        self.temperatures.send((*id, *value));
                    }
                    self.changes.send(data_point.value);
                }
            }
        }

        self.snapshots.send(SnapshotUpdated);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{domain::Room, timeseries::DataFrame},
        device_state::DeviceAvailabilityConfig,
        t,
        trigger::TriggerModule,
    };
    use infrastructure::{SQLiteDatabase, event_channel};

    #[test]
    fn publication_separates_changes_from_updates_and_preserves_latest_point_time() -> anyhow::Result<()> {
        let path = std::env::temp_dir().join(format!("rusty-publication-{}.sqlite", rand::random::<u64>()));
        std::fs::File::create_new(&path)?;
        let db = SQLiteDatabase::open(&path)?;
        let (trigger_tx, trigger_rx) = event_channel(1, "triggers");
        let (device_changes, device_rx) = event_channel(1, "device_changes");
        let (device_updates, _device_updates_rx) = event_channel(1, "device_updates");
        let triggers = TriggerModule::new(db.clone(), trigger_tx)?;
        let devices = DeviceStateClient::new(
            db.clone(),
            DeviceAvailabilityConfig {
                default_offline_after: t!(1 hours),
                overrides: vec![],
            },
            device_changes,
            device_updates,
        )?;
        let (changes_tx, mut changes) = event_channel(8, "changes");
        let (temperatures_tx, mut temperatures) = event_channel(8, "temperatures");
        let (updates_tx, updates) = event_channel(4, "updates");
        let (snapshots_tx, snapshots) = event_channel(8, "snapshots");
        let module = HomeStateModule::new(
            db.clone(),
            t!(1 hours),
            device_rx,
            trigger_rx,
            triggers.client(),
            devices,
            snapshots_tx,
            updates_tx,
            changes_tx,
            temperatures_tx,
        )?;
        let client = module.client();
        let now = t!(now);
        let changed = t!(1 minutes ago);
        let id = Temperature::Room(Room::LivingRoom);
        let current = HomeStateValue::Temperature(id, DegreeCelsius(21.0));
        let frame = DataFrame::new([
            DataPoint::new(HomeStateValue::Temperature(id, DegreeCelsius(20.0)), t!(2 minutes ago)),
            DataPoint::new(current.clone(), changed),
        ]);
        let outside = DataFrame::new([DataPoint::new(
            HomeStateValue::Temperature(Temperature::Outside, DegreeCelsius(7.0)),
            now,
        )]);
        let result = StateCalculationResult::new(
            now,
            [
                (id.into(), frame),
                (Temperature::Outside.into(), outside),
                (Temperature::BedroomCorner.into(), DataFrame::empty()),
            ]
            .into(),
        );
        let first = StateSnapshot::new(result);
        module.emit_events(&first, &StateSnapshot::default());
        module.emit_events(&first, &client.snapshot().context("missing first snapshot")?);
        assert_eq!(updates.len(), 4);
        assert_eq!(snapshots.len(), 2);
        assert_eq!(changes.len(), 2);
        assert!([changes.try_recv()?, changes.try_recv()?].contains(&current));
        assert_eq!(temperatures.try_recv()?, (id, DegreeCelsius(21.0)));
        assert!(temperatures.is_empty());
        let snapshot = client.snapshot().context("missing snapshot")?;
        assert_eq!(snapshot.timestamp(), now);
        assert_eq!(snapshot.try_get(id)?.timestamp, changed);
        assert_eq!(snapshot.try_get(id)?.value, DegreeCelsius(21.0));
        assert!(snapshot.get(Temperature::BedroomCorner).is_none());

        // A stalled metrics receiver must not interfere with control or state publication.
        let next_value = HomeStateValue::Temperature(id, DegreeCelsius(22.0));
        let next_frame = DataFrame::new([DataPoint::new(next_value.clone(), now)]);
        let next = StateCalculationResult::new(now, [(id.into(), next_frame)].into());
        module.emit_events(&StateSnapshot::new(next), &snapshot);
        assert_eq!(updates.len(), 4);
        assert_eq!(snapshots.len(), 3);
        assert_eq!(changes.try_recv()?, next_value);
        assert_eq!(temperatures.try_recv()?, (id, DegreeCelsius(22.0)));
        assert_eq!(
            client.snapshot().context("missing latest snapshot")?.try_get(id)?.value,
            DegreeCelsius(22.0)
        );
        let rows = db
            .for_reading()?
            .query_row("SELECT count(*) FROM home_state", [], |row| row.get::<_, i64>(0))?;
        assert_eq!(rows, 0, "event publication must not write history");
        drop((module, triggers, db));
        std::fs::remove_file(path)?;
        Ok(())
    }
}
