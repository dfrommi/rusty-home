use std::collections::HashMap;

use anyhow::{Context, ensure};
use infrastructure::MqttSender;
use tokio::sync::{Mutex, RwLock, mpsc};

use crate::core::{domain::Radiator, unit::DegreeCelsius};

use super::{
    ThermostatReport, ThermostatTarget,
    adapter::{send_external_temperature, send_target},
};

pub(super) struct ThermostatService {
    sender: MqttSender,
    states: RwLock<HashMap<Radiator, ThermostatReport>>,
    operation_locks: HashMap<Radiator, Mutex<()>>,
    report_sender: mpsc::Sender<ThermostatReport>,
}

impl ThermostatService {
    pub fn new(sender: MqttSender, report_sender: mpsc::Sender<ThermostatReport>) -> Self {
        Self {
            sender,
            states: RwLock::new(HashMap::new()),
            operation_locks: Radiator::variants()
                .iter()
                .map(|radiator| (*radiator, Mutex::new(())))
                .collect(),
            report_sender,
        }
    }

    pub async fn handle_report(&self, report: ThermostatReport) -> anyhow::Result<()> {
        self.states.write().await.insert(report.radiator, report.clone());
        self.report_sender
            .send_timeout(report, tokio::time::Duration::from_secs(5))
            .await
            .context("Failed to deliver thermostat report")
    }

    pub async fn current_state(&self, radiator: Radiator) -> Option<ThermostatReport> {
        self.states.read().await.get(&radiator).cloned()
    }

    pub async fn set_target(&self, radiator: Radiator, target: ThermostatTarget) -> anyhow::Result<()> {
        let operation = self
            .operation_locks
            .get(&radiator)
            .context("Missing thermostat operation lock")?;
        let _guard = operation.lock().await;

        ensure!(
            self.current_state(radiator).await.is_some(),
            "No thermostat state received yet for {radiator}"
        );

        send_target(&self.sender, radiator, &target).await
    }

    pub async fn set_external_temperature(&self, radiator: Radiator, temperature: DegreeCelsius) -> anyhow::Result<()> {
        let operation = self
            .operation_locks
            .get(&radiator)
            .context("Missing thermostat operation lock")?;
        let _guard = operation.lock().await;

        send_external_temperature(&self.sender, radiator, temperature).await
    }
}
