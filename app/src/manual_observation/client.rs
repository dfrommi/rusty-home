use super::{
    HeatingStatus, InvalidObservation, ManualObservation, ManualObservationEvent,
    adapter::{db_sqlite::SQLiteObservationRepository, energy_reading_sqlite::SQLiteEnergyReadingRepository},
};
use crate::core::{domain::Radiator, time::DateTime};
use infrastructure::{EventEmitter, SQLiteDatabase};
use serde::{Deserialize, de::IntoDeserializer};
use std::sync::Arc;

#[derive(Clone)]
pub struct ManualObservationClient {
    db: SQLiteDatabase,
    observations: SQLiteObservationRepository,
    energy_readings: SQLiteEnergyReadingRepository,
    events: Arc<EventEmitter<ManualObservationEvent>>,
}

impl ManualObservationClient {
    pub(super) fn new(
        db: SQLiteDatabase,
        observations: SQLiteObservationRepository,
        energy_readings: SQLiteEnergyReadingRepository,
        events: EventEmitter<ManualObservationEvent>,
    ) -> Self {
        Self {
            db,
            observations,
            energy_readings,
            events: Arc::new(events),
        }
    }

    pub fn record(&self, mut observation: ManualObservation) -> anyhow::Result<()> {
        observation.sender = observation.sender.trim().to_owned();
        if observation.sender.is_empty()
            || observation.kind.is_empty()
            || observation.kind.trim() != observation.kind
            || observation.value.is_null()
            || observation.name.as_ref().is_some_and(|s| s.trim().is_empty())
            || observation.context.as_ref().is_some_and(|c| !c.is_object())
        {
            return Err(InvalidObservation("Invalid observation").into());
        }
        let mut connection = self.db.for_writing()?;
        let tx = connection.transaction()?;
        self.observations.insert(&tx, &observation)?;
        let heating_total = if observation.kind == "heating" {
            let name = observation
                .name
                .as_deref()
                .ok_or(InvalidObservation("Missing radiator"))?;
            let radiator = Radiator::deserialize(name.into_deserializer())
                .map_err(|_: serde::de::value::Error| InvalidObservation("Unknown radiator"))?;
            let history = self.energy_readings.history(&tx, radiator)?;
            let (reading, total) = history.prepare(radiator, &observation, DateTime::now())?;
            self.energy_readings.insert(&tx, radiator, reading)?;
            Some(total)
        } else {
            None
        };
        tx.commit()?;
        self.events.send(ManualObservationEvent {
            observation,
            heating_total,
        });
        Ok(())
    }

    pub fn heating_status(&self) -> anyhow::Result<Vec<HeatingStatus>> {
        let now = DateTime::now();
        let db = self.db.for_reading()?;
        Radiator::variants()
            .iter()
            .map(|&r| Ok(self.energy_readings.history(&db, r)?.status(r, now)))
            .collect()
    }
}
