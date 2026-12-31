use crate::manual_observation::ManualObservation;
use rusqlite::{Connection, params};

#[derive(Clone)]
pub struct SQLiteObservationRepository(());

impl SQLiteObservationRepository {
    pub fn new(db: &Connection) -> anyhow::Result<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS manual_observation (
                id INTEGER PRIMARY KEY,
                type TEXT NOT NULL,
                name TEXT,
                value TEXT NOT NULL CHECK(json_valid(value)),
                unit TEXT,
                context TEXT CHECK(context IS NULL OR json_valid(context)),
                sender TEXT NOT NULL,
                timestamp_us INTEGER NOT NULL
            ) STRICT;
            CREATE INDEX IF NOT EXISTS idx_manual_observation_history ON manual_observation(type,name,timestamp_us DESC);",
        )?;
        Ok(Self(()))
    }

    pub fn insert(&self, db: &Connection, observation: &ManualObservation) -> anyhow::Result<()> {
        db.execute(
            "INSERT INTO manual_observation (type, name, value, unit, context, sender, timestamp_us)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                observation.kind,
                observation.name,
                observation.value.to_string(),
                observation.unit,
                observation.context.as_ref().map(ToString::to_string),
                observation.sender,
                observation.timestamp.unix_micros(),
            ],
        )?;
        Ok(())
    }
}
