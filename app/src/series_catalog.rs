use rusqlite::{Connection, params};

use crate::{device_state::DeviceStateId, home_state::HomeStateId};

/// Run after both state repositories have registered their tags.
pub fn sync(connection: &mut Connection) -> rusqlite::Result<()> {
    let tx = connection.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS series_catalog (
            dataset TEXT NOT NULL,
            channel TEXT NOT NULL,
            name TEXT NOT NULL,
            value_type TEXT,
            active INTEGER NOT NULL CHECK (active IN (0, 1)),
            PRIMARY KEY (dataset, channel, name)
        ) STRICT;
        UPDATE series_catalog SET active = 0 WHERE active = 1;
        -- Tags retired before the first sync have no known Rust type.
        INSERT OR IGNORE INTO series_catalog (dataset, channel, name, active)
            SELECT 'device_state', channel, name, 0 FROM device_state_tag
            UNION ALL
            SELECT 'home_state', channel, name, 0 FROM home_state_tag;",
    )?;
    {
        let mut update = tx.prepare(
            "UPDATE series_catalog SET value_type = ?1, active = 1
             WHERE dataset = ?2 AND channel = ?3 AND name = ?4",
        )?;
        let devices = DeviceStateId::variants()
            .into_iter()
            .map(|id| ("device_state", id.ext_id(), id.value_type_name()));
        let home = HomeStateId::variants()
            .into_iter()
            .map(|id| ("home_state", id.ext_id(), id.value_type_name()));
        for (dataset, tag, value_type) in devices.chain(home) {
            update.execute(params![value_type, dataset, tag.type_name(), tag.variant_name()])?;
        }
    }
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_refreshes_payload_types_and_preserves_retired_series() -> rusqlite::Result<()> {
        let mut db = Connection::open_in_memory()?;
        db.execute_batch(
            "CREATE TABLE device_state_tag(channel, name);
             CREATE TABLE home_state_tag(channel, name);
             INSERT INTO device_state_tag VALUES ('heating_set_point', 'retired'), ('heating_set_point', 'lower::bedroom');
             INSERT INTO home_state_tag VALUES ('heating_set_point', 'heating_zone::bathroom');",
        )?;
        sync(&mut db)?;
        db.execute_batch(
            "UPDATE series_catalog SET value_type = 'OldType' WHERE active = 1;
             INSERT INTO series_catalog VALUES ('home_state', 'old', 'sensor', 'bool', 1);",
        )?;
        sync(&mut db)?;
        let mut query = db.prepare("SELECT name, value_type, active FROM series_catalog ORDER BY name")?;
        let rows = query
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        assert_eq!(
            rows,
            vec![
                ("heating_zone::bathroom".into(), Some("Range<DegreeCelsius>".into()), true),
                ("lower::bedroom".into(), Some("DegreeCelsius".into()), true),
                ("retired".into(), None, false),
                ("sensor".into(), Some("bool".into()), false),
            ]
        );
        Ok(())
    }
}
