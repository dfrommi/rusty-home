use std::time::Instant;

use rusqlite::Connection;

use crate::{
    core::{domain::Radiator, time::DateTime, unit::*},
    device_state::{DeviceStateValue as V, domain::*},
};

use super::{decode, encode};

// Legacy REAL codecs for the migration check and benchmark only.
fn to_f64_value(value: &DeviceStateValue) -> f64 {
    match value {
        DeviceStateValue::AllergenIndex(_, v) => v.into(),
        DeviceStateValue::CurrentPowerUsage(_, v) => v.into(),
        DeviceStateValue::FanActivity(_, v) => v.into(),
        DeviceStateValue::EffectiveValveOpening(_, v) => v.into(),
        DeviceStateValue::ValveOpeningLimit(_, v) => v.into(),
        DeviceStateValue::LightLevel(_, v) => v.into(),
        DeviceStateValue::ParticulateMatter(_, v) => v.into(),
        DeviceStateValue::RelativeHumidity(_, v) => v.into(),
        DeviceStateValue::HeatingSetPoint(_, v) => v.into(),
        DeviceStateValue::Temperature(_, v) => v.into(),
        DeviceStateValue::TotalEnergyConsumption(_, v) => v.into(),
        DeviceStateValue::TotalRadiatorConsumption(_, v) => v.into(),
        DeviceStateValue::CompletionTime(_, v) => v.unix_millis() as f64,
        DeviceStateValue::EnergySaving(_, v)
        | DeviceStateValue::ThermostatHeating(_, v)
        | DeviceStateValue::ThermostatInHeatMode(_, v)
        | DeviceStateValue::IsRunning(_, v)
        | DeviceStateValue::Opened(_, v)
        | DeviceStateValue::PowerAvailable(_, v)
        | DeviceStateValue::Presence(_, v) => f64::from(*v),
    }
}

fn from_f64_value(id: DeviceStateId, value: f64) -> DeviceStateValue {
    fn bool_of(f: f64) -> bool {
        f > f64::EPSILON
    }

    match id {
        DeviceStateId::AllergenIndex(id) => DeviceStateValue::AllergenIndex(id, value.into()),
        DeviceStateId::EnergySaving(id) => DeviceStateValue::EnergySaving(id, bool_of(value)),
        DeviceStateId::CompletionTime(id) => {
            DeviceStateValue::CompletionTime(id, DateTime::from_unix_millis(value.round() as i64))
        }
        DeviceStateId::Opened(id) => DeviceStateValue::Opened(id, bool_of(value)),
        DeviceStateId::ParticulateMatter(id) => DeviceStateValue::ParticulateMatter(id, value.into()),
        DeviceStateId::PowerAvailable(id) => DeviceStateValue::PowerAvailable(id, bool_of(value)),
        DeviceStateId::Presence(id) => DeviceStateValue::Presence(id, bool_of(value)),
        DeviceStateId::CurrentPowerUsage(id) => DeviceStateValue::CurrentPowerUsage(id, value.into()),
        DeviceStateId::FanActivity(id) => DeviceStateValue::FanActivity(id, value.into()),
        DeviceStateId::EffectiveValveOpening(id) => DeviceStateValue::EffectiveValveOpening(id, value.into()),
        DeviceStateId::ValveOpeningLimit(id) => DeviceStateValue::ValveOpeningLimit(id, value.into()),
        DeviceStateId::ThermostatHeating(id) => DeviceStateValue::ThermostatHeating(id, bool_of(value)),
        DeviceStateId::ThermostatInHeatMode(id) => DeviceStateValue::ThermostatInHeatMode(id, bool_of(value)),
        DeviceStateId::IsRunning(id) => DeviceStateValue::IsRunning(id, bool_of(value)),
        DeviceStateId::LightLevel(id) => DeviceStateValue::LightLevel(id, value.into()),
        DeviceStateId::RelativeHumidity(id) => DeviceStateValue::RelativeHumidity(id, value.into()),
        DeviceStateId::HeatingSetPoint(id) => DeviceStateValue::HeatingSetPoint(id, value.into()),
        DeviceStateId::Temperature(id) => DeviceStateValue::Temperature(id, value.into()),
        DeviceStateId::TotalEnergyConsumption(id) => DeviceStateValue::TotalEnergyConsumption(id, value.into()),
        DeviceStateId::TotalRadiatorConsumption(id) => DeviceStateValue::TotalRadiatorConsumption(id, value.into()),
    }
}

fn samples() -> Vec<V> {
    let r = Radiator::Bedroom;
    vec![
        V::AllergenIndex(AllergenIndex::LivingRoom, AllergenIndexValue(3)),
        V::CompletionTime(
            CompletionTime::WashingMachineEstimated,
            DateTime::from_static_iso("2026-03-10T12:00:00.123Z"),
        ),
        V::EnergySaving(EnergySaving::LivingRoomTv, true),
        V::CurrentPowerUsage(CurrentPowerUsage::Fridge, Watt(23.7)),
        V::FanActivity(FanActivity::LivingRoomAirPurifier, FanSpeed::Medium),
        V::EffectiveValveOpening(EffectiveValveOpening::Radiator(r), Percent(45.0)),
        V::ValveOpeningLimit(ValveOpeningLimit::Radiator(r), Percent(80.0)),
        V::ThermostatHeating(ThermostatHeating::Radiator(r), false),
        V::ThermostatInHeatMode(ThermostatInHeatMode::Radiator(r), true),
        V::IsRunning(IsRunning::WashingMachine, true),
        V::LightLevel(LightLevel::Kitchen, Lux(123)),
        V::Opened(Opened::KitchenWindow, false),
        V::ParticulateMatter(ParticulateMatter::LivingRoomPM25, MicrogramsPerCubicMeter(3.2)),
        V::PowerAvailable(PowerAvailable::Dehumidifier, true),
        V::Presence(Presence::AtHomeDennis, false),
        V::RelativeHumidity(RelativeHumidity::Outside, Percent(51.5)),
        V::HeatingSetPoint(HeatingSetPoint::Lower(r), DegreeCelsius(19.5)),
        V::Temperature(Temperature::Outside, DegreeCelsius(-2.1)),
        V::TotalEnergyConsumption(TotalEnergyConsumption::Fridge, KiloWattHours(123.456)),
        V::TotalRadiatorConsumption(TotalRadiatorConsumption::LivingRoomBig, HeatingUnit(1234.0)),
    ]
}

#[test]
fn device_payloads_round_trip_from_legacy_values() -> anyhow::Result<()> {
    for value in samples() {
        let id = DeviceStateId::from(&value);
        let legacy = from_f64_value(id, to_f64_value(&value));
        assert_eq!(legacy, value);
        let json = serde_json::to_string(&legacy)?;
        assert_eq!(decode(id, &json)?, value);
        match value {
            V::FanActivity(..) => assert_eq!(json, r#""Medium""#),
            V::Presence(..) => assert_eq!(json, "false"),
            V::LightLevel(..) => assert_eq!(json, "123"),
            V::Temperature(..) => assert_eq!(json, "-2.1"),
            V::CompletionTime(..) => assert_eq!(decode(id, r#""2026-03-10T12:00:00.123Z""#)?, value),
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn device_payloads_preserve_precision_beyond_legacy_storage() -> anyhow::Result<()> {
    for value in [
        V::LightLevel(LightLevel::Kitchen, Lux(i64::MAX)),
        V::CompletionTime(
            CompletionTime::WashingMachineEstimated,
            DateTime::from_static_iso("2026-03-10T12:00:00.123456Z"),
        ),
        V::CurrentPowerUsage(CurrentPowerUsage::Fridge, Watt(0.1 + 0.2)),
    ] {
        assert_eq!(decode(DeviceStateId::from(&value), &serde_json::to_string(&value)?)?, value);
    }
    Ok(())
}

#[test]
fn device_payload_validation_rejects_invalid_values() -> anyhow::Result<()> {
    let id = DeviceStateId::Presence(Presence::AtHomeDennis);
    for json in ["1", "null", "true false"] {
        assert!(decode(id, json).is_err());
    }
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let value = V::CurrentPowerUsage(CurrentPowerUsage::Fridge, Watt(number));
        // serde_json encodes non-finite floats as null. Validate before persisting.
        assert!(encode(DeviceStateId::from(&value), &value).is_err());
    }
    Ok(())
}

#[test]
#[ignore = "manual in-memory SQLite comparison; run with --release -- --ignored --nocapture"]
fn benchmark_device_payloads() -> anyhow::Result<()> {
    let values = samples();
    let ids: Vec<_> = values.iter().map(DeviceStateId::from).collect();
    const ROWS: usize = 100_000;
    for format in ["REAL", "TEXT"] {
        let db = Connection::open_in_memory()?;
        db.execute_batch(&format!("CREATE TABLE points(tag_id INTEGER NOT NULL, value {format} NOT NULL, timestamp_us INTEGER NOT NULL) STRICT; BEGIN"))?;
        let mut insert = db.prepare("INSERT INTO points VALUES (?, ?, ?)")?;
        let start = Instant::now();
        for i in 0..ROWS {
            let tag = i % values.len();
            let value = &values[tag];
            let timestamp = 1_800_000_000_000_000_i64 + i as i64;
            if format == "REAL" {
                insert.execute((tag as i64, to_f64_value(value), timestamp))?;
            } else {
                let json = encode(ids[tag], value)?;
                insert.execute((tag as i64, json, timestamp))?;
            }
        }
        db.execute_batch("COMMIT")?;
        let write = start.elapsed();
        let bytes: i64 = db.query_row(
            "SELECT page_count * page_size FROM pragma_page_count, pragma_page_size",
            [],
            |row| row.get(0),
        )?;
        let start = Instant::now();
        let mut query = db.prepare("SELECT tag_id, value FROM points")?;
        let mut rows = query.query([])?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            let tag = row.get::<_, i64>(0)? as usize;
            let value = if format == "REAL" {
                from_f64_value(ids[tag], row.get(1)?)
            } else {
                decode(ids[tag], row.get_ref(1)?.as_str()?)?
            };
            assert_eq!(value, values[tag]);
            count += 1;
        }
        assert_eq!(count, ROWS);
        eprintln!("{format}: {bytes} bytes, write {write:?}, scan {:?}", start.elapsed());
    }
    Ok(())
}

#[test]
#[ignore = "requires LEGACY_DB and MIGRATED_DB snapshots"]
fn verify_device_migration() -> anyhow::Result<()> {
    use crate::core::id::ExternalId;
    use rusqlite::OpenFlags;
    let open = |key| -> anyhow::Result<_> {
        Ok(Connection::open_with_flags(
            std::env::var(key)?,
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?)
    };
    let old = open("LEGACY_DB")?;
    let new = open("MIGRATED_DB")?;
    let mut ids = std::collections::HashMap::new();
    let mut tags = new.prepare("SELECT id, channel, name FROM device_state_tag")?;
    let mut tags = tags.query([])?;
    while let Some(row) = tags.next()? {
        let ext = ExternalId::new(row.get::<_, String>(1)?, row.get::<_, String>(2)?);
        ids.insert(row.get::<_, i64>(0)?, DeviceStateId::try_from(ext).ok());
    }
    let sql = "SELECT id, tag_id, timestamp_us, value FROM device_state ORDER BY id";
    let mut before = old.prepare(sql)?;
    let mut after = new.prepare(sql)?;
    let mut before = before.query([])?;
    let mut after = after.query([])?;
    let (mut typed, mut retired) = (0, 0);
    while let Some(row) = before.next()? {
        let migrated = after.next()?.expect("missing migrated row");
        for column in 0..3 {
            assert_eq!(row.get::<_, i64>(column)?, migrated.get::<_, i64>(column)?);
        }
        let number = row.get::<_, f64>(3)?;
        let json = migrated.get_ref(3)?.as_str()?;
        if let Some(id) = ids[&row.get::<_, i64>(1)?] {
            assert_eq!(decode(id, json)?, from_f64_value(id, number));
            typed += 1;
        } else {
            assert_eq!(serde_json::from_str::<f64>(json)?, number);
            retired += 1;
        }
    }
    assert!(after.next()?.is_none());
    eprintln!("verified {typed} typed and {retired} retired rows");
    Ok(())
}
