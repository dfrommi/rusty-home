mod adapter;
mod availability;
mod availability_service;
mod domain;
mod state_service;

use crate::client::{HomeAssistantClient, LgTvClient, TasmotaClient, Z2mClient};
use anyhow::Context;
pub use availability::*;
pub use domain::*;
use infrastructure::{EventBus, EventListener, SQLiteDatabase};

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
            energy_meter::EnergyMeterIncomingDataSource,
            homeassistant::HomeAssistantIncomingDataSource,
            lgtv::LgtvIncomingDataSource,
            tado::TadoIncomingDataSource,
            tasmota::TasmotaIncomingDataSource,
            thermostat::ThermostatIncomingDataSource,
            z2m::Z2mIncomingDataSource,
        },
        availability_service::DeviceAvailabilityService,
        state_service::DeviceStateService,
    },
    frontends::energy_meter::EnergyReading,
};

#[derive(Debug, Clone)]
pub enum DeviceStateEvent {
    Updated(DataPoint<DeviceStateValue>),
    Changed(#[allow(dead_code)] DataPoint<DeviceStateValue>),
}

//Trait would be better, but no dyn support for async fn makes it too cumbersome
#[derive(Clone)]
pub struct DeviceStateClient {
    service: Arc<DeviceStateService>,
    availability_service: Arc<DeviceAvailabilityService>,
}

pub struct DeviceStateModule {
    service: Arc<DeviceStateService>,
    availability_service: Arc<DeviceAvailabilityService>,
    event_bus: EventBus<DeviceStateEvent>,
    tasmota_ds: TasmotaIncomingDataSource,
    z2m_ds: Z2mIncomingDataSource,
    thermostat_ds: ThermostatIncomingDataSource,
    ha_ds: HomeAssistantIncomingDataSource,
    lgtv_ds: LgtvIncomingDataSource,
    energy_meter_ds: EnergyMeterIncomingDataSource,
    tado_ds: TadoIncomingDataSource,
}

impl DeviceStateModule {
    pub async fn new(
        tasmota: &TasmotaClient,
        z2m: &Z2mClient,
        lgtv: &LgTvClient,
        ha_client: HomeAssistantClient,
        energy_reading_rx: EventListener<DataPoint<EnergyReading>>,
        tado: &crate::settings::TadoSettings,
        availability_config: DeviceAvailabilityConfig,
        sqlite_database: SQLiteDatabase,
        thermostat_reports: tokio::sync::mpsc::Receiver<crate::acl::thermostat::ThermostatReport>,
        thermostat_device_ids: Vec<String>,
    ) -> anyhow::Result<Self> {
        let tasmota_ds = TasmotaIncomingDataSource::new(tasmota).await?;
        let z2m_ds = Z2mIncomingDataSource::new(z2m).await?;
        let thermostat_ds = ThermostatIncomingDataSource::new(thermostat_reports, thermostat_device_ids);
        let ha_ds = HomeAssistantIncomingDataSource::new(ha_client).await?;
        let lgtv_ds = LgtvIncomingDataSource::new(lgtv).await?;
        let energy_meter_ds = EnergyMeterIncomingDataSource::new(energy_reading_rx);
        let tado_ds = TadoIncomingDataSource::new(tado).context("Error creating Tado adapter")?;

        let event_bus = EventBus::new(128);

        let client = DeviceStateClient::new(sqlite_database, availability_config, &event_bus)?;
        Ok(DeviceStateModule {
            service: client.service,
            availability_service: client.availability_service,
            event_bus,
            tasmota_ds,
            z2m_ds,
            thermostat_ds,
            ha_ds,
            lgtv_ds,
            energy_meter_ds,
            tado_ds,
        })
    }

    pub fn client(&self) -> DeviceStateClient {
        DeviceStateClient {
            service: self.service.clone(),
            availability_service: self.availability_service.clone(),
        }
    }

    pub fn subscribe(&self) -> EventListener<DeviceStateEvent> {
        self.event_bus.subscribe()
    }

    pub fn initialize_availability(&self) -> anyhow::Result<()> {
        let mut items = HashSet::new();
        items.extend(self.tasmota_ds.availability_items());
        items.extend(self.z2m_ds.availability_items());
        items.extend(self.thermostat_ds.availability_items());
        items.extend(self.ha_ds.availability_items());
        items.extend(self.lgtv_ds.availability_items());
        items.extend(self.energy_meter_ds.availability_items());
        items.extend(self.tado_ds.availability_items());

        self.availability_service.initialize(items)
    }

    pub async fn run(mut self) {
        loop {
            let (source, updates) = tokio::select! {
                updates = self.tasmota_ds.recv_multi() => ("Tasmota", updates),
                updates = self.z2m_ds.recv_multi() => ("Z2M", updates),
                updates = self.thermostat_ds.recv_multi() => ("Thermostat", updates),
                updates = self.ha_ds.recv_multi() => ("HomeAssistant", updates),
                updates = self.lgtv_ds.recv_multi() => ("LGTV", updates),
                updates = self.energy_meter_ds.recv_multi() => ("EnergyMeter", updates),
                updates = self.tado_ds.recv_multi() => ("Tado", updates),
            };

            let Some(updates) = updates else {
                tracing::error!("Device state data source {} closed; stopping device state module", source);
                return;
            };

            self.process_incoming_data(updates);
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
}

impl DeviceStateClient {
    pub fn new(
        sqlite_database: SQLiteDatabase,
        availability_config: DeviceAvailabilityConfig,
        event_bus: &EventBus<DeviceStateEvent>,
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
        let service = DeviceStateService::new(sqlite_state_repo, sqlite_database, event_bus.emitter());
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
