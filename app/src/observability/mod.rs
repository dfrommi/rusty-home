mod adapter;
mod domain;

pub use infrastructure::meter::increment as system_metric_increment;
pub use infrastructure::meter::set as system_metric_set;

use adapter::{availability_metrics, device_metrics, home_metrics, repository::VictoriaRepository};
use domain::Metric;
use infrastructure::EventListener;

use crate::{
    core::time::DateTime,
    device_state::{DeviceStateClient, DeviceStateEvent},
    home_state::HomeStateEvent,
    t,
};

pub struct ObservabilityModule {
    repo: VictoriaRepository,
    device_state_events: EventListener<DeviceStateEvent>,
    home_state_events: EventListener<HomeStateEvent>,
    device_state_client: DeviceStateClient,
}

impl ObservabilityModule {
    pub fn new(
        victoria_url: String,
        device_state_events: EventListener<DeviceStateEvent>,
        home_state_events: EventListener<HomeStateEvent>,
        device_state_client: DeviceStateClient,
    ) -> Self {
        Self {
            repo: VictoriaRepository::new(victoria_url),
            device_state_events,
            home_state_events,
            device_state_client,
        }
    }

    pub async fn run(mut self) {
        let mut device_state_timer = tokio::time::interval(std::time::Duration::from_secs(30));
        let mut availability_timer = tokio::time::interval(std::time::Duration::from_secs(60));
        // Missed metric polls are stale and must not create a database/export burst after recovery.
        device_state_timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        availability_timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut batch = MetricBatch::new();

        loop {
            let metrics = tokio::select! {
                event = self.device_state_events.recv() => match event {
                    Some(DeviceStateEvent::Updated(dp)) => device_metrics::to_metrics(dp),
                    _ => vec![],
                },
                _ = device_state_timer.tick() => self.collect_device_metrics(),
                event = self.home_state_events.recv() => match event {
                    Some(HomeStateEvent::Updated(dp)) => home_metrics::to_metrics(dp),
                    _ => vec![],
                },
                _ = availability_timer.tick() => self.collect_availability_metrics(),
            };
            batch.append(metrics);
            batch.flush_if_due(&self.repo).await;
        }
    }

    fn collect_device_metrics(&self) -> Vec<Metric> {
        match self.device_state_client.get_current_for_all() {
            Ok(states) => states.into_values().flat_map(device_metrics::to_metrics).collect(),
            Err(e) => {
                tracing::error!("Error fetching current device states for metrics export: {:?}", e);
                vec![]
            }
        }
    }

    fn collect_availability_metrics(&self) -> Vec<Metric> {
        match self.device_state_client.get_item_availabilities() {
            Ok(records) => records.into_iter().flat_map(availability_metrics::to_metrics).collect(),
            Err(e) => {
                tracing::error!("Error fetching item availabilities for metrics export: {:?}", e);
                vec![]
            }
        }
    }
}

struct MetricBatch {
    metrics: Vec<Metric>,
    last_flush: DateTime,
}

impl MetricBatch {
    const MAX_BATCH: usize = 500;

    fn new() -> Self {
        Self {
            metrics: Vec::with_capacity(Self::MAX_BATCH),
            last_flush: t!(now),
        }
    }

    fn append(&mut self, metrics: Vec<Metric>) {
        for mut metric in metrics {
            // Export the sampling time, not the last state change.
            metric.timestamp = t!(now);
            self.metrics.push(metric);
        }
    }

    async fn flush_if_due(&mut self, repo: &VictoriaRepository) {
        if self.metrics.len() < Self::MAX_BATCH && self.last_flush.elapsed() < t!(15 seconds) {
            return;
        }
        if let Err(e) = repo.push(&self.metrics).await {
            tracing::error!("Error pushing metrics to VictoriaMetrics: {:?}", e);
            return; // Keep the batch for the next attempt.
        }
        tracing::info!("Flushed {} metrics to VictoriaMetrics", self.metrics.len());
        self.metrics.clear();
        self.last_flush = t!(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::MetricId;
    use mockito::Server;

    fn sample() -> Metric {
        Metric {
            id: MetricId {
                name: "sample".into(),
                labels: vec![],
            },
            value: 42.0,
            timestamp: t!(1 hours ago),
        }
    }

    #[tokio::test]
    async fn elapsed_flush_retries_the_original_sample_after_failure() {
        let mut server = Server::new_async().await;
        let repo = VictoriaRepository::new(server.url());
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        let body = format!("sample 42 {}\n", now.unix_millis());
        let failed = server
            .mock("POST", "/api/v1/import/prometheus")
            .match_body(body.as_str())
            .expect(1)
            .with_status(503)
            .create_async()
            .await;
        let mut batch = now
            .eval_timeshifted(async {
                let mut batch = MetricBatch::new();
                batch.append(vec![sample()]);
                batch
            })
            .await;
        (now + t!(14 seconds)).eval_timeshifted(batch.flush_if_due(&repo)).await;
        assert!(!failed.matched_async().await);
        (now + t!(15 seconds)).eval_timeshifted(batch.flush_if_due(&repo)).await;
        failed.assert_async().await;
        failed.remove_async().await;
        let retry = server
            .mock("POST", "/api/v1/import/prometheus")
            .match_body(body.as_str())
            .expect(1)
            .with_status(204)
            .create_async()
            .await;
        (now + t!(16 seconds)).eval_timeshifted(batch.flush_if_due(&repo)).await;
        (now + t!(17 seconds)).eval_timeshifted(batch.flush_if_due(&repo)).await;
        retry.assert_async().await;
    }

    #[tokio::test]
    async fn full_batch_flushes_without_waiting_for_time_threshold() {
        let mut server = Server::new_async().await;
        let repo = VictoriaRepository::new(server.url());
        let now = DateTime::from_static_iso("2026-01-01T12:00:00Z");
        let line = format!("sample 42 {}\n", now.unix_millis());
        let premature = server
            .mock("POST", "/api/v1/import/prometheus")
            .match_body(line.repeat(499).as_str())
            .expect(0)
            .create_async()
            .await;
        let export = server
            .mock("POST", "/api/v1/import/prometheus")
            .match_body(line.repeat(500).as_str())
            .expect(1)
            .with_status(204)
            .create_async()
            .await;
        now.eval_timeshifted(async {
            let mut batch = MetricBatch::new();
            batch.append(vec![sample(); 499]);
            batch.flush_if_due(&repo).await;
            batch.append(vec![sample()]);
            batch.flush_if_due(&repo).await;
        })
        .await;
        premature.assert_async().await;
        export.assert_async().await;
    }
}
