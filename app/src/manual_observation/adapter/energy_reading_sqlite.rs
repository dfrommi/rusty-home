use crate::{
    core::{domain::Radiator, time::DateTime},
    manual_observation::{HeatingHistory, HeatingReading},
};
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Clone)]
pub struct SQLiteEnergyReadingRepository(());

impl SQLiteEnergyReadingRepository {
    pub fn new(db: &Connection) -> anyhow::Result<Self> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS energy_reading (
                id INTEGER PRIMARY KEY,
                type TEXT NOT NULL,
                name TEXT NOT NULL,
                value REAL NOT NULL,
                timestamp_us INTEGER NOT NULL,
                year_end INTEGER NOT NULL CHECK (year_end IN (0, 1))
            ) STRICT;",
        )?;
        Ok(Self(()))
    }

    pub fn insert(&self, db: &Connection, radiator: Radiator, reading: HeatingReading) -> anyhow::Result<()> {
        db.execute(
            "INSERT INTO energy_reading(type,name,value,timestamp_us,year_end) VALUES ('heating',?1,?2,?3,?4)",
            params![
                radiator.ext_id().variant_name(),
                reading.value,
                reading.timestamp.unix_micros(),
                reading.year_end
            ],
        )?;
        Ok(())
    }

    pub fn history(&self, db: &Connection, radiator: Radiator) -> anyhow::Result<HeatingHistory> {
        let id = radiator.ext_id();
        let name = id.variant_name();
        let row = db
            .query_row(
                "SELECT value, timestamp_us, year_end FROM energy_reading
                 WHERE type = 'heating' AND name = ?1 ORDER BY timestamp_us DESC, id DESC LIMIT 1",
                [name],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let latest = match row {
            Some((value, us, year_end)) => Some(HeatingReading {
                value,
                timestamp: DateTime::try_from_unix_micros(us)
                    .ok_or_else(|| anyhow::anyhow!("Invalid energy timestamp"))?,
                year_end,
            }),
            None => None,
        };
        let closed_total = db.query_row(
            "SELECT total(value) FROM energy_reading WHERE type='heating' AND name=?1 AND year_end=1",
            [name],
            |r| r.get(0),
        )?;
        Ok(HeatingHistory { latest, closed_total })
    }
}
