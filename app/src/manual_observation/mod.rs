mod adapter;
mod client;
mod domain;

pub use adapter::http_server::ObservationUser;
use adapter::{db_sqlite::SQLiteObservationRepository, energy_reading_sqlite::SQLiteEnergyReadingRepository};
pub use client::ManualObservationClient;
pub use domain::*;
use infrastructure::{EventEmitter, SQLiteDatabase};

#[derive(Clone)]
pub struct ManualObservationModule {
    client: ManualObservationClient,
}

impl ManualObservationModule {
    pub fn new(db: SQLiteDatabase, events: EventEmitter<ManualObservationEvent>) -> anyhow::Result<Self> {
        let (observations, energy_readings) = {
            let connection = db.for_writing()?;
            (
                SQLiteObservationRepository::new(&connection)?,
                SQLiteEnergyReadingRepository::new(&connection)?,
            )
        };
        Ok(Self {
            client: ManualObservationClient::new(db, observations, energy_readings, events),
        })
    }

    pub fn client(&self) -> ManualObservationClient {
        self.client.clone()
    }

    pub fn new_web_service(&self, users: Vec<ObservationUser>) -> actix_web::Scope {
        adapter::http_server::scope(self.client(), users)
    }
}
