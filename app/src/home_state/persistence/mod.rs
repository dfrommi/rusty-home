use std::collections::HashMap;

use anyhow::{Context, Result};
use infrastructure::SQLiteDatabase;
use rusqlite::{Connection, params};
use serde::de::DeserializeSeed;

use crate::core::{
    time::DateTime,
    timeseries::{DataFrame, DataPoint},
};
use crate::home_state::{HomeStateId, HomeStateValue, StateCalculationResult, StateSnapshot};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS home_state_tag (
    id INTEGER PRIMARY KEY,
    channel TEXT NOT NULL,
    name TEXT NOT NULL,
    UNIQUE (channel, name)
) STRICT;
CREATE TABLE IF NOT EXISTS home_state (
    id INTEGER PRIMARY KEY,
    tag_id INTEGER NOT NULL REFERENCES home_state_tag(id),
    timestamp_us INTEGER NOT NULL,
    value TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS home_state_tag_timestamp_id_idx
    ON home_state (tag_id, timestamp_us DESC, id DESC);
";

struct Tag {
    id: i64,
    latest: Option<(i64, HomeStateValue)>,
}

pub struct HomeStateHistory {
    db: SQLiteDatabase,
    tags: HashMap<HomeStateId, Tag>,
    retry: Option<StateSnapshot>,
}

impl HomeStateHistory {
    pub fn restore(db: SQLiteDatabase, cutoff: DateTime) -> Result<(Self, StateCalculationResult)> {
        let mut frames = HashMap::new();
        let tags = {
            let mut connection = db.for_writing()?;
            let tx = connection.transaction()?;
            tx.execute_batch(SCHEMA)?;
            let mut tags = HashMap::new();
            for id in HomeStateId::variants() {
                let external = id.ext_id();
                let (tag_id, frame) =
                    load_tag(&tx, id, cutoff).with_context(|| format!("Loading home state {external}"))?;
                let latest = frame
                    .last()
                    .map(|point| (point.timestamp.unix_micros(), point.value.clone()));
                if latest.is_some() {
                    frames.insert(id, frame);
                }
                tags.insert(id, Tag { id: tag_id, latest });
            }
            tx.commit()?;
            tags
        };
        Ok((
            Self { db, tags, retry: None },
            StateCalculationResult::new(DateTime::now(), frames),
        ))
    }

    #[tracing::instrument(name = "record_home_state", skip_all, fields(retry = self.retry.is_some(), changes = tracing::field::Empty))]
    pub fn record(&mut self, snapshot: &StateSnapshot) {
        // Retry once before the next snapshot. Don't build an unbounded queue on disk failure.
        if let Some(previous) = self.retry.take()
            && let Err(error) = self.save(&previous)
        {
            tracing::error!(?error, "Retry failed; home-state history may have gaps");
        }
        match self.save(snapshot) {
            Ok(changes) => {
                tracing::Span::current().record("changes", changes);
            }
            Err(error) => {
                tracing::error!(?error, "Failed to store home state; retrying on next publication");
                self.retry = Some(snapshot.clone());
            }
        }
    }

    fn save(&mut self, snapshot: &StateSnapshot) -> Result<usize> {
        let mut changes = Vec::new();
        for id in HomeStateId::variants() {
            let Some(point) = snapshot.get(id) else {
                continue;
            };
            let tag = &self.tags[&id];
            let mut timestamp = point.timestamp.unix_micros();
            if let Some((last_time, last_value)) = &tag.latest {
                if last_value == &point.value {
                    continue;
                }
                // Keep stored changes ordered even if the clock moves backwards.
                if timestamp <= *last_time {
                    timestamp = snapshot.timestamp().unix_micros().max(*last_time);
                }
            }
            match validated_json(id, &point.value) {
                Ok(json) => changes.push((id, timestamp, point.value, json)),
                Err(error) => tracing::error!(?id, ?error, "Skipping invalid home-state value"),
            }
        }
        if changes.is_empty() {
            return Ok(0);
        }
        let mut connection = self.db.for_writing()?;
        let tx = connection.transaction()?;
        {
            let mut insert =
                tx.prepare_cached("INSERT INTO home_state(tag_id, timestamp_us, value) VALUES (?1, ?2, ?3)")?;
            for (id, timestamp, _, json) in &changes {
                insert.execute(params![self.tags[id].id, timestamp, json])?;
            }
        }
        tx.commit()?;
        let count = changes.len();
        for (id, timestamp, v, _) in changes {
            if let Some(tag) = self.tags.get_mut(&id) {
                tag.latest = Some((timestamp, v));
            }
        }
        Ok(count)
    }
}

fn validated_json(id: HomeStateId, value: &HomeStateValue) -> serde_json::Result<String> {
    let json = serde_json::to_string(value)?;
    // Serde encodes non-finite floats as null. Never commit a value that breaks restart.
    id.deserialize(&mut serde_json::Deserializer::from_str(&json))?;
    Ok(json)
}

fn load_tag(connection: &Connection, id: HomeStateId, cutoff: DateTime) -> Result<(i64, DataFrame<HomeStateValue>)> {
    let external = id.ext_id();
    let key = params![external.type_name(), external.variant_name()];
    connection
        .prepare_cached("INSERT INTO home_state_tag(channel, name) VALUES (?1, ?2) ON CONFLICT DO NOTHING")?
        .execute(key)?;
    let tag_id = connection
        .prepare_cached("SELECT id FROM home_state_tag WHERE channel = ?1 AND name = ?2")?
        .query_row(key, |row| row.get::<_, i64>(0))?;
    // Include the change active at the cutoff, even for long-lived states.
    let mut select = connection.prepare_cached(
        "SELECT timestamp_us, value FROM home_state
         WHERE tag_id = ?1 AND timestamp_us >= COALESCE(
             (SELECT MAX(timestamp_us) FROM home_state WHERE tag_id = ?1 AND timestamp_us <= ?2), ?2)
         ORDER BY timestamp_us, id",
    )?;
    let mut rows = select.query(params![tag_id, cutoff.unix_micros()])?;
    let mut points = Vec::new();
    while let Some(row) = rows.next()? {
        let timestamp = DateTime::try_from_unix_micros(row.get(0)?).context("Invalid home-state timestamp")?;
        let value = id.deserialize(&mut serde_json::Deserializer::from_str(row.get_ref(1)?.as_str()?))?;
        points.push(DataPoint::new(value, timestamp));
    }
    Ok((tag_id, DataFrame::new(points)))
}

#[cfg(test)]
mod tests;
