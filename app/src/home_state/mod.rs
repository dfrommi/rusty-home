mod calc;
mod items;

use anyhow::Context;

pub use calc::{StateCalculationResult, StateSnapshot};
use infrastructure::EventEmitter;
use infrastructure::{EventBus, EventListener};
pub use items::*;

use crate::core::time::{DateTime, Duration};
use crate::core::timeseries::DataPoint;
use crate::device_state::DeviceStateClient;
use crate::device_state::DeviceStateEvent;
use crate::home_state::calc::{bootstrap_context, calculate_next_result};
use crate::trigger::TriggerClient;
use crate::trigger::TriggerEvent;

#[derive(Debug, Clone)]
pub enum HomeStateEvent {
    SnapshotUpdated(StateSnapshot),
    Updated(DataPoint<HomeStateValue>),
    Changed(DataPoint<HomeStateValue>),
}

pub struct HomeStateModule {
    duration: Duration,
    device_state: DeviceStateClient,
    trigger_client: TriggerClient,
    device_state_rx: EventListener<DeviceStateEvent>,
    trigger_rx: EventListener<TriggerEvent>,
    event_bus: EventBus<HomeStateEvent>,
    //TODO in service
    event_emitter: EventEmitter<HomeStateEvent>,
}

impl HomeStateModule {
    pub fn new(
        duration: Duration,
        device_state_rx: EventListener<DeviceStateEvent>,
        trigger_rx: EventListener<TriggerEvent>,
        trigger_client: TriggerClient,
        device_state: DeviceStateClient,
    ) -> Self {
        let event_bus = EventBus::new(256);
        Self {
            duration,
            device_state,
            trigger_client,
            device_state_rx,
            trigger_rx,
            event_emitter: event_bus.emitter(),
            event_bus,
        }
    }

    pub fn subscribe(&self) -> EventListener<HomeStateEvent> {
        self.event_bus.subscribe()
    }

    pub async fn bootstrap(&self) -> anyhow::Result<StateCalculationResult> {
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
                    if let Some(DeviceStateEvent::Changed(_)) = event {
                        debounce_sleeper.as_mut().reset(Instant::now() + debounce_duration);
                    }
                    continue;
                }
                event = self.trigger_rx.recv() => {
                    if !matches!(event, Some(TriggerEvent::TriggerAdded)) {
                        continue;
                    }
                }
                () = &mut debounce_sleeper => {}
            }

            state_result = self.update_context(state_result);
            debounce_sleeper.as_mut().reset(Instant::now() + scheduled_duration);
        }
    }

    #[tracing::instrument(skip_all)]
    fn update_context(&self, old_result: StateCalculationResult) -> StateCalculationResult {
        tracing::trace!("Updating home state context");

        let duration = self.duration.clone();
        let device_state = self.device_state.clone();
        let trigger_client = self.trigger_client.clone();
        let new_result = {
            let _span = tracing::trace_span!("calculate_next_result", parallel = !DateTime::is_shifted()).entered();
            calculate_next_result(duration, old_result.clone(), device_state, trigger_client)
        };

        self.emit_events(&new_result, &old_result);

        tracing::trace!("Completed update of home state context");

        new_result
    }

    #[tracing::instrument(skip_all)]
    fn emit_events(&self, new_result: &StateCalculationResult, old_result: &StateCalculationResult) {
        let new_snapshot = StateSnapshot::new(new_result.clone());

        for state in HomeStateId::variants() {
            if let Some(data_point) = new_snapshot.get(state) {
                self.event_emitter.send(HomeStateEvent::Updated(data_point.clone()));

                if old_result
                    .get_latest(state)
                    .is_none_or(|previous| previous.value != data_point.value)
                {
                    self.event_emitter.send(HomeStateEvent::Changed(data_point));
                }
            }
        }

        self.event_emitter.send(HomeStateEvent::SnapshotUpdated(new_snapshot));
    }
}
