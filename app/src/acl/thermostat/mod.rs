mod adapter;
mod domain;
mod service;
mod sync;

use std::sync::Arc;

use crate::client::Z2mClient;
use infrastructure::{EventEmitter, EventListener};

pub use domain::{ThermostatReport, ThermostatTarget, ThermostatUpdate};

use crate::{
    core::{domain::Radiator, unit::DegreeCelsius},
    home_state::{HomeStateClient, Temperature},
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
    pub async fn new(z2m: Z2mClient, reports: EventEmitter<ThermostatReport>) -> anyhow::Result<(Self, Vec<String>)> {
        let adapter = Z2mThermostatAdapter::new(&z2m).await?;
        let service = Arc::new(ThermostatService::new(z2m, reports));

        Ok((Self { adapter, service }, Z2mThermostatAdapter::device_ids()))
    }

    pub fn client(&self) -> ThermostatClient {
        ThermostatClient {
            service: self.service.clone(),
        }
    }

    pub async fn run(mut self, temperatures: EventListener<(Temperature, DegreeCelsius)>, home_state: HomeStateClient) {
        let sync_runner = ThermostatSyncRunner::new(temperatures, home_state);
        let client = self.client();
        let service = self.service.clone();

        tokio::select! {
            () = async move {
                while let Some(report) = self.adapter.recv().await {
                    match report {
                        Ok(report) => service.handle_report(report).await,
                        Err(error) => tracing::error!("Error parsing thermostat Z2M report: {error:#}"),
                    }
                }
            } => {}
            () = sync_runner.run(client) => {}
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
