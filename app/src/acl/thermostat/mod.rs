mod adapter;
mod domain;
mod service;
mod sync;

use std::sync::Arc;

use infrastructure::{EventListener, Mqtt};
use tokio::sync::mpsc;

pub use domain::{ThermostatReport, ThermostatTarget, ThermostatUpdate};

use crate::{
    core::{domain::Radiator, unit::DegreeCelsius},
    home_state::HomeStateEvent,
};

use adapter::Z2mThermostatAdapter;
use service::ThermostatService;
use sync::ThermostatSyncRunner;

pub struct ThermostatModule {
    adapter: Z2mThermostatAdapter,
    service: Arc<ThermostatService>,
}

#[derive(Clone)]
pub struct ThermostatClient {
    service: Arc<ThermostatService>,
}

impl ThermostatModule {
    pub async fn new(
        mqtt: &mut Mqtt,
        z2m_event_topic: &str,
    ) -> anyhow::Result<(Self, mpsc::Receiver<ThermostatReport>, Vec<String>)> {
        let adapter = Z2mThermostatAdapter::new(mqtt, z2m_event_topic).await?;
        let (report_sender, report_receiver) = mpsc::channel(64);
        let service = Arc::new(ThermostatService::new(adapter.sender.clone(), report_sender));

        Ok((Self { adapter, service }, report_receiver, Z2mThermostatAdapter::device_ids()))
    }

    pub fn client(&self) -> ThermostatClient {
        ThermostatClient {
            service: self.service.clone(),
        }
    }

    pub async fn run(mut self, home_state_events: EventListener<HomeStateEvent>) {
        let sync_runner = ThermostatSyncRunner::new(self.client(), home_state_events);
        let service = self.service.clone();

        tokio::select! {
            () = async move {
                while let Some(report) = self.adapter.recv().await {
                    match report {
                        Ok(report) => {
                            if let Err(error) = service.handle_report(report).await {
                                tracing::error!("Failed to handle thermostat report: {error:#}");
                                return;
                            }
                        }
                        Err(error) => tracing::error!("Error parsing thermostat Z2M report: {error:#}"),
                    }
                }
            } => {}
            () = sync_runner.run() => {}
        }
    }
}

impl ThermostatClient {
    #[allow(dead_code)]
    pub async fn current_state(&self, radiator: Radiator) -> Option<ThermostatReport> {
        self.service.current_state(radiator).await
    }

    pub async fn is_reflected(&self, radiator: Radiator, target: &ThermostatTarget) -> anyhow::Result<bool> {
        self.service.is_reflected(radiator, target).await
    }

    pub async fn set_target(&self, radiator: Radiator, target: ThermostatTarget) -> anyhow::Result<ThermostatUpdate> {
        self.service.set_target(radiator, target).await
    }
    pub async fn set_external_temperature(&self, radiator: Radiator, temperature: DegreeCelsius) -> anyhow::Result<()> {
        self.service.set_external_temperature(radiator, temperature).await
    }
}
