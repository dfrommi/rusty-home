use std::time::Instant;

use rusqlite::Connection;
use serde::de::DeserializeSeed;

use super::{from_f64_value, to_f64_value};
use crate::{
    core::{domain::Radiator, time::DateTime, unit::*},
    device_state::{DeviceStateValue as V, domain::*},
};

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

fn decode(id: DeviceStateId, json: &str) -> serde_json::Result<V> {
    let mut de = serde_json::Deserializer::from_str(json);
    let value = id.deserialize(&mut de)?;
    de.end()?;
    Ok(value)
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
        assert!(decode(DeviceStateId::from(&value), &serde_json::to_string(&value)?).is_err());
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
                let json = serde_json::to_string(value)?;
                decode(ids[tag], &json)?;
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
