mod adapter;
mod availability;
mod availability_service;
mod domain;
mod state_service;

use crate::client::{HomeAssistantClient, LgTvClient, TasmotaClient, Z2mClient};
use anyhow::Context;
pub use availability::*;
pub use domain::*;
use infrastructure::{EventEmitter, EventListener, SQLiteDatabase};

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use crate::{
    core::{
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
    },
    device_state::{
        adapter::{
            IncomingDataSource,
            db::{SQLiteDeviceAvailabilityRepository, SQLiteDeviceStateRepository},
            homeassistant::HomeAssistantIncomingDataSource,
            lgtv::LgtvIncomingDataSource,
            manual_observation::ManualObservationIncomingDataSource,
            tado::TadoIncomingDataSource,
            tasmota::TasmotaIncomingDataSource,
            thermostat::ThermostatIncomingDataSource,
            z2m::Z2mIncomingDataSource,
        },
        availability_service::DeviceAvailabilityService,
        state_service::DeviceStateService,
    },
    manual_observation::ManualObservationEvent,
};

#[derive(Clone)]
pub struct DeviceStateClient {
    service: Arc<DeviceStateService>,
    availability_service: Arc<DeviceAvailabilityService>,
}

pub struct DeviceStateModule {
    client: DeviceStateClient,
    tasmota_ds: TasmotaIncomingDataSource,
    z2m_ds: Z2mIncomingDataSource,
    thermostat_ds: ThermostatIncomingDataSource,
    hue_ds: adapter::hue::HueIncomingDataSource,
    ha_ds: HomeAssistantIncomingDataSource,
    lgtv_ds: LgtvIncomingDataSource,
    manual_observation_ds: ManualObservationIncomingDataSource,
    tado_ds: TadoIncomingDataSource,
}

impl DeviceStateModule {
    pub async fn new(
        tasmota: &TasmotaClient,
        z2m: &Z2mClient,
        lgtv: &LgTvClient,
        ha_client: HomeAssistantClient,
        hue: &crate::client::HueClient,
        manual_observation_rx: EventListener<ManualObservationEvent>,
        tado: &crate::settings::TadoSettings,
        availability_config: DeviceAvailabilityConfig,
        sqlite_database: SQLiteDatabase,
        thermostat_reports: EventListener<crate::acl::thermostat::ThermostatReport>,
        thermostat_device_ids: Vec<String>,
        changes: tokio::sync::watch::Sender<()>,
        updates: EventEmitter<DataPoint<DeviceStateValue>>,
    ) -> anyhow::Result<Self> {
        let tasmota_ds = TasmotaIncomingDataSource::new(tasmota).await?;
        let z2m_ds = Z2mIncomingDataSource::new(z2m).await?;
        let thermostat_ds = ThermostatIncomingDataSource::new(thermostat_reports, thermostat_device_ids);
        let hue_ds = adapter::hue::HueIncomingDataSource(hue.subscribe());
        let ha_ds = HomeAssistantIncomingDataSource::new(ha_client).await?;
        let lgtv_ds = LgtvIncomingDataSource::new(lgtv).await?;
        let manual_observation_ds = ManualObservationIncomingDataSource::new(manual_observation_rx);
        let tado_ds = TadoIncomingDataSource::new(tado).context("Error creating Tado adapter")?;

        let client = DeviceStateClient::new(sqlite_database, availability_config, changes, updates)?;
        Ok(DeviceStateModule {
            client,
            tasmota_ds,
            z2m_ds,
            thermostat_ds,
            hue_ds,
            ha_ds,
            lgtv_ds,
            manual_observation_ds,
            tado_ds,
        })
    }

    pub fn client(&self) -> DeviceStateClient {
        self.client.clone()
    }

    pub fn initialize_availability(&self) -> anyhow::Result<()> {
        let mut items = HashSet::new();
        items.extend(self.tasmota_ds.availability_items());
        items.extend(self.z2m_ds.availability_items());
        items.extend(self.thermostat_ds.availability_items());
        items.extend(self.ha_ds.availability_items());
        items.extend(self.lgtv_ds.availability_items());
        items.extend(self.manual_observation_ds.availability_items());
        items.extend(self.tado_ds.availability_items());

        self.client.availability_service.initialize(items)
    }

    pub async fn run(self) {
        // Race source lifetimes, not batches. Cancelling a receive between HTTP
        // requests can discard data that the adapter has already collected.
        let source = tokio::select! {
            () = self.client.run_source(self.tasmota_ds) => "Tasmota",
            () = self.client.run_source(self.z2m_ds) => "Z2M",
            () = self.client.run_source(self.thermostat_ds) => "Thermostat",
            () = self.client.run_source(self.hue_ds) => "Hue",
            () = self.client.run_source(self.ha_ds) => "HomeAssistant",
            () = self.client.run_source(self.lgtv_ds) => "LGTV",
            () = self.client.run_source(self.manual_observation_ds) => "ManualObservation",
            () = self.client.run_source(self.tado_ds) => "Tado",
        };
        tracing::error!("Device state data source {} closed; stopping device state module", source);
    }
}

impl DeviceStateClient {
    async fn run_source(&self, mut source: impl IncomingDataSource) {
        while let Some(updates) = source.recv_multi().await {
            self.process_incoming_data(updates);
            // Buffered batches (e.g. Home Assistant startup) may never await I/O.
            tokio::task::yield_now().await;
        }
    }

    fn process_incoming_data(&self, updates: Vec<adapter::IncomingData>) {
        for update in updates {
            match update {
                adapter::IncomingData::StateValue(data_point) => {
                    if let Err(error) = self.service.handle_state_update(data_point) {
                        tracing::error!("Error saving device state update: {error:#}");
                    }
                }
                adapter::IncomingData::ItemAvailability(device_availability) => {
                    if let Err(error) = self.availability_service.handle_update(device_availability) {
                        tracing::error!("Error saving device availability update: {error:#}");
                    }
                }
            }
        }
    }

    pub fn new(
        sqlite_database: SQLiteDatabase,
        availability_config: DeviceAvailabilityConfig,
        changes: tokio::sync::watch::Sender<()>,
        updates: EventEmitter<DataPoint<DeviceStateValue>>,
    ) -> anyhow::Result<Self> {
        let (sqlite_availability_repo, sqlite_state_repo) = {
            let connection = sqlite_database.for_writing()?;
            (
                SQLiteDeviceAvailabilityRepository::new(&connection)?,
                SQLiteDeviceStateRepository::new(&connection)?,
            )
        };
        let availability_service =
            DeviceAvailabilityService::new(sqlite_availability_repo, sqlite_database.clone(), availability_config);
        let service = DeviceStateService::new(sqlite_state_repo, sqlite_database, changes, updates);
        Ok(Self {
            service: Arc::new(service),
            availability_service: Arc::new(availability_service),
        })
    }

    pub fn get_latest_for_device(&self, id: &DeviceStateId) -> anyhow::Result<Option<DataPoint<DeviceStateValue>>> {
        self.service.get_latest_for_device(id)
    }

    pub fn get_state_since(
        &self,
        id: &DeviceStateId,
        since: DateTime,
    ) -> anyhow::Result<Option<DataFrame<DeviceStateValue>>> {
        self.service.get_state_since(id, since)
    }

    #[tracing::instrument(skip(self))]
    pub fn get_current_for_all(&self) -> anyhow::Result<HashMap<DeviceStateId, DataPoint<DeviceStateValue>>> {
        self.service.get_current_for_all()
    }

    pub fn get_item_availabilities(&self) -> anyhow::Result<Vec<DeviceAvailabilityStatus>> {
        self.availability_service.get_item_availabilities()
    }
}

#[cfg(test)]
mod ingestion_tests;
