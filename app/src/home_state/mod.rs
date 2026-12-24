mod calc;
mod items;
mod persistence;

pub use calc::{StateCalculationResult, StateSnapshot};
use infrastructure::{EventEmitter, EventListener};
pub use items::*;
use tokio::sync::watch;

use crate::core::time::{DateTime, Duration};
use crate::core::{timeseries::DataPoint, unit::DegreeCelsius};
use crate::device_state::DeviceStateClient;
use crate::home_state::calc::calculate_next_result;
use crate::trigger::{TriggerClient, TriggerEvent};

#[derive(Clone)]
pub struct HomeStateClient {
    latest: watch::Receiver<Option<StateSnapshot>>,
}

impl HomeStateClient {
    #[cfg(test)]
    pub fn with_snapshot(snapshot: StateSnapshot) -> Self {
        Self {
            latest: watch::channel(Some(snapshot)).1,
        }
    }

    pub fn snapshot(&self) -> Option<StateSnapshot> {
        self.latest.borrow().clone()
    }

    pub fn into_snapshots(self) -> watch::Receiver<Option<StateSnapshot>> {
        self.latest
    }
}

pub struct HomeStateModule {
    history: persistence::HomeStateHistory,
    result: StateCalculationResult,
    duration: Duration,
    device_state: DeviceStateClient,
    trigger_client: TriggerClient,
    device_state_rx: watch::Receiver<()>,
    trigger_rx: EventListener<TriggerEvent>,
    snapshots: watch::Sender<Option<StateSnapshot>>,
    updates: EventEmitter<DataPoint<HomeStateValue>>,
    changes: EventEmitter<HomeStateValue>,
    temperatures: EventEmitter<(Temperature, DegreeCelsius)>,
}

impl HomeStateModule {
    pub fn new(
        db: infrastructure::SQLiteDatabase,
        duration: Duration,
        device_state_rx: watch::Receiver<()>,
        trigger_rx: EventListener<TriggerEvent>,
        trigger_client: TriggerClient,
        device_state: DeviceStateClient,
        updates: EventEmitter<DataPoint<HomeStateValue>>,
        changes: EventEmitter<HomeStateValue>,
        temperatures: EventEmitter<(Temperature, DegreeCelsius)>,
    ) -> anyhow::Result<Self> {
        let (history, result) = persistence::HomeStateHistory::restore(db, DateTime::now() - duration.clone())?;
        Ok(Self {
            history,
            result,
            duration,
            device_state,
            trigger_client,
            device_state_rx,
            trigger_rx,
            snapshots: watch::channel(None).0,
            updates,
            changes,
            temperatures,
        })
    }

    pub fn client(&self) -> HomeStateClient {
        HomeStateClient {
            latest: self.snapshots.subscribe(),
        }
    }

    pub async fn run(mut self) {
        while wait_for_update(&mut self.device_state_rx, &mut self.trigger_rx)
            .await
            .is_some()
        {
            self.update_context();
        }
    }

    #[tracing::instrument(skip_all)]
    pub fn update_context(&mut self) {
        let old_result = std::mem::take(&mut self.result);
        tracing::trace!("Updating home state context");

        // Compare the first publication with restored values.
        let previous = self
            .snapshots
            .borrow()
            .clone()
            .unwrap_or_else(|| StateSnapshot::new(&old_result));
        let duration = self.duration.clone();
        let device_state = self.device_state.clone();
        let trigger_client = self.trigger_client.clone();
        self.result = {
            let _span = tracing::trace_span!("calculate_next_result", parallel = !DateTime::is_shifted()).entered();
            calculate_next_result(duration, old_result, device_state, trigger_client)
        };

        let snapshot = StateSnapshot::new(&self.result);
        self.emit_events(&snapshot, &previous);
        self.history.record(&snapshot);

        tracing::trace!("Completed update of home state context");
    }

    #[tracing::instrument(skip_all)]
    fn emit_events(&self, new_snapshot: &StateSnapshot, previous: &StateSnapshot) {
        self.snapshots.send_replace(Some(new_snapshot.clone()));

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
    }
}

async fn wait_for_update(devices: &mut watch::Receiver<()>, triggers: &mut EventListener<TriggerEvent>) -> Option<()> {
    use tokio::time::{self, Duration, Instant};

    let deadline = Instant::now() + Duration::from_secs(30);
    let wake = time::sleep_until(deadline);
    tokio::pin!(wake);
    loop {
        tokio::select! {
            biased;
            () = &mut wake => return Some(()),
            event = triggers.recv() => return event.map(|_| ()),
            result = devices.changed() => {
                result.ok()?;
                // A continuous stream must not postpone periodic reconciliation.
                wake.as_mut().reset(deadline.min(Instant::now() + Duration::from_millis(50)));
            }
        }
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
    use anyhow::Context;
    use infrastructure::{SQLiteDatabase, event_channel};

    #[tokio::test(start_paused = true)]
    async fn device_bursts_debounce_but_cannot_delay_reconciliation_or_triggers() {
        use tokio::time::{Duration, Instant, sleep};
        let (tx, mut devices) = watch::channel(());
        let (trigger, mut triggers) = event_channel(1, "triggers");
        let start = Instant::now();
        tx.send_replace(());
        let burst = async {
            sleep(Duration::from_millis(40)).await;
            for _ in 0..100 {
                tx.send_replace(());
            }
        };
        let (result, _) = tokio::join!(wait_for_update(&mut devices, &mut triggers), burst);
        assert_eq!(result, Some(()));
        assert_eq!(start.elapsed(), Duration::from_millis(90));

        let start = Instant::now();
        let late_change = async {
            sleep(Duration::from_millis(29_990)).await;
            tx.send_replace(());
        };
        let (result, _) = tokio::join!(wait_for_update(&mut devices, &mut triggers), late_change);
        assert_eq!(result, Some(()));
        assert_eq!(start.elapsed(), Duration::from_secs(30));
        tx.send_replace(());
        trigger.send(TriggerEvent::TriggerAdded);
        assert_eq!(wait_for_update(&mut devices, &mut triggers).await, Some(()));
        assert_eq!(start.elapsed(), Duration::from_secs(30));
    }

    #[test]
    fn publication_separates_changes_from_updates_and_preserves_latest_point_time() -> anyhow::Result<()> {
        let path = std::env::temp_dir().join(format!("rusty-publication-{}.sqlite", rand::random::<u64>()));
        std::fs::File::create_new(&path)?;
        let db = SQLiteDatabase::open(&path)?;
        let (trigger_tx, trigger_rx) = event_channel(1, "triggers");
        let (device_changes, device_rx) = watch::channel(());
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
        let module = HomeStateModule::new(
            db.clone(),
            t!(1 hours),
            device_rx,
            trigger_rx,
            triggers.client(),
            devices,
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
        assert_eq!(module.client().snapshot().unwrap().timestamp(), now);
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
