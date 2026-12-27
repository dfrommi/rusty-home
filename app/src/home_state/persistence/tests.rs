use super::*;
use crate::{
    core::{
        domain::HeatingZone,
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
        unit::DegreeCelsius,
    },
    home_state::{ControlMode, HeatingControlMode, StateCalculationResult, Temperature},
    t,
};

fn snapshot(now: DateTime, changed: DateTime, temperature: f64, trigger: i64) -> StateSnapshot {
    let values = [
        HomeStateValue::Temperature(Temperature::Outside, DegreeCelsius(temperature)),
        HomeStateValue::HeatingControlMode(
            HeatingControlMode::HeatingZone(HeatingZone::Bedroom),
            ControlMode::Manual {
                temperature: DegreeCelsius(19.5),
                trigger_id: trigger.into(),
            },
        ),
    ];
    let frames = values
        .into_iter()
        .map(|value| (HomeStateId::from(&value), DataFrame::new([DataPoint::new(value, changed)])))
        .collect();
    StateSnapshot::new(StateCalculationResult::new(now, frames))
}

#[test]
fn stores_complete_initial_snapshot_and_only_changes_across_restart() -> Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let now = t!(now);
    let changed = t!(1 hours ago);
    let first = snapshot(now, changed, 12.5, 42);
    let (mut history, _) = HomeStateHistory::restore(db.clone(), t!(25 hours ago))?;
    history.record(&first);
    history.record(&first);
    drop(history);
    let (mut history, _) = HomeStateHistory::restore(db.clone(), t!(25 hours ago))?;
    history.record(&snapshot(now, now, 12.5, 42));
    history.record(&snapshot(now, t!(2 hours ago), 12.5, 43));
    let reader = db.for_reading()?;
    let count: i64 = reader.query_row("SELECT count(*) FROM home_state", [], |row| row.get(0))?;
    assert_eq!(count, 3);
    let point: (i64, f64) = reader.query_row(
        "SELECT timestamp_us, json_extract(value,'$') FROM home_state WHERE json_type(value)='real'",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!(point, (changed.unix_micros(), 12.5));
    let mut modes = reader.prepare(
        "SELECT timestamp_us, json_extract(value,'$.mode'),
                json_extract(value,'$.temperature'), json_extract(value,'$.trigger_id')
            FROM home_state WHERE json_type(value)='object' ORDER BY id",
    )?;
    let rows = modes
        .query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String, f64, i64)>>>()?;
    assert_eq!(
        rows,
        [
            (changed.unix_micros(), "manual".into(), 19.5, 42),
            (now.unix_micros(), "manual".into(), 19.5, 43)
        ]
    );
    Ok(())
}

#[test]
fn retired_heating_modes_are_neither_rewritten_nor_used_as_new_control_modes() -> Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let legacy = r#"{"mode":"Sleep"}"#;
    {
        let conn = db.for_writing()?;
        conn.execute_batch(SCHEMA)?;
        conn.execute(
            "INSERT INTO home_state_tag(channel, name) VALUES ('target_heating_mode', 'heating_zone::bedroom')",
            [],
        )?;
        conn.execute(
            "INSERT INTO home_state(tag_id, timestamp_us, value) VALUES (last_insert_rowid(), ?1, ?2)",
            params![t!(1 hours ago).unix_micros(), legacy],
        )?;
    }
    let (mut history, restored) = HomeStateHistory::restore(db.clone(), t!(25 hours ago))?;
    let mode = HeatingControlMode::HeatingZone(HeatingZone::Bedroom).into();
    assert!(restored.get_latest(mode).is_none());
    let now = t!(now);
    history.record(&snapshot(now, now, 12.5, 42));
    let (_, restarted) = HomeStateHistory::restore(db.clone(), t!(25 hours ago))?;
    assert!(restarted.get_latest(mode).is_some());
    let unchanged: String = db.for_reading()?.query_row(
        "SELECT value FROM home_state s JOIN home_state_tag t ON s.tag_id=t.id WHERE channel='target_heating_mode'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(unchanged, legacy);
    Ok(())
}

#[test]
fn failed_batch_rolls_back_and_retries_before_next_change() -> Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let (mut history, _) = HomeStateHistory::restore(db.clone(), t!(25 hours ago))?;
    db.for_writing()?.execute_batch(
        "CREATE TRIGGER fail_second BEFORE INSERT ON home_state
            WHEN EXISTS (SELECT 1 FROM home_state) BEGIN SELECT RAISE(ABORT, 'test'); END;",
    )?;
    let now = t!(now);
    history.record(&snapshot(now, t!(1 minutes ago), 10.0, 42));
    let count = || {
        db.for_reading()?
            .query_row("SELECT count(*) FROM home_state", [], |row| row.get::<_, i64>(0))
            .map_err(anyhow::Error::from)
    };
    assert_eq!(count()?, 0);
    db.for_writing()?.execute_batch("DROP TRIGGER fail_second")?;
    history.record(&snapshot(now, now, 11.0, 42));
    assert_eq!(count()?, 3);
    Ok(())
}

#[test]
fn sqlite_round_trip_preserves_values_and_flat_fields() -> Result<()> {
    use crate::{
        core::{
            domain::{Radiator, Room},
            range::Range,
            unit::{FanSpeed, RateOfChange},
        },
        home_state::{
            BedroomScenario, CompletionTime, FanActivity, HeatingAction, HeatingReason, HeatingScenario,
            HeatingSetPoint, MoistureExposure, PanelWarmth, PanelWarmthDemand, Presence, RadiatorAction,
            RadiatorReason, Scenario, TemperatureChange,
        },
    };
    let db = Connection::open_in_memory()?;
    let mut statement = db.prepare("SELECT ?1")?;
    let zone = HeatingZone::Bedroom;
    let values = [
        HomeStateValue::HeatingSetPoint(
            HeatingSetPoint::HeatingZone(zone),
            Range::new(DegreeCelsius(19.1), DegreeCelsius(19.5)),
        ),
        HomeStateValue::TemperatureChange(
            TemperatureChange::Room(Room::Bedroom),
            RateOfChange::new(DegreeCelsius(-0.25), t!(15 minutes)),
        ),
        HomeStateValue::HeatingControlMode(
            HeatingControlMode::HeatingZone(zone),
            ControlMode::Off {
                trigger_id: i64::MAX.into(),
            },
        ),
        HomeStateValue::HeatingControlMode(HeatingControlMode::HeatingZone(zone), ControlMode::Auto),
        HomeStateValue::HeatingScenario(
            HeatingScenario::HeatingZone(zone),
            Scenario::Bedroom(BedroomScenario::PreparingForBed),
        ),
        HomeStateValue::PanelWarmthDemand(PanelWarmthDemand::HeatingZone(zone), PanelWarmth::Bedtime),
        HomeStateValue::HeatingAction(HeatingAction::Radiator(Radiator::Bedroom), RadiatorAction::Start),
        HomeStateValue::HeatingReason(HeatingReason::Radiator(Radiator::Bedroom), RadiatorReason::Bedtime),
        HomeStateValue::MoistureExposure(MoistureExposure::BedroomCorner, t!(0 minutes)),
        HomeStateValue::MoistureExposure(MoistureExposure::BedroomCorner, t!(135 minutes)),
        HomeStateValue::MoistureExposure(MoistureExposure::BedroomCorner, t!(24 hours)),
        HomeStateValue::Presence(Presence::LivingRoomCouch, false),
        HomeStateValue::FanActivity(FanActivity::LivingRoomAirPurifier, FanSpeed::Medium),
        HomeStateValue::CompletionTime(
            CompletionTime::WashingMachineEstimated,
            DateTime::from_unix_millis(1797768751262),
        ),
    ];
    for original in values {
        let id = HomeStateId::from(&original);
        let stored: String = statement.query_row([serde_json::to_string(&original)?], |row| row.get(0))?;
        let decoded = id.deserialize(&mut serde_json::Deserializer::from_str(&stored))?;
        assert_eq!(decoded, original);
        let json = serde_json::from_str::<serde_json::Value>(&stored)?;
        // The Parquet exporter handles scalar columns and one level of object fields.
        if let Some(fields) = json.as_object() {
            assert!(
                fields
                    .values()
                    .all(|v| v.is_boolean() || v.is_number() || v.is_string()),
                "{json}"
            );
        }
        match decoded {
            HomeStateValue::TemperatureChange(..) => {
                assert_eq!(json, serde_json::json!({"per_hour":-1.0}))
            }
            HomeStateValue::CompletionTime(_, time) => {
                assert_eq!(
                    DateTime::from_iso(json.as_str().context("expected ISO datetime")?)?.unix_millis(),
                    time.unix_millis()
                );
            }
            HomeStateValue::HeatingSetPoint(..) => assert_eq!(json, serde_json::json!({"min":19.1,"max":19.5})),
            HomeStateValue::HeatingScenario(..) => {
                assert_eq!(json, serde_json::json!({"room":"bedroom","scenario":"preparing_for_bed"}))
            }
            HomeStateValue::PanelWarmthDemand(..) => assert_eq!(json, "bedtime"),
            HomeStateValue::HeatingAction(..) => assert_eq!(json, "start"),
            HomeStateValue::HeatingReason(..) => assert_eq!(json, "bedtime"),
            HomeStateValue::Presence(..) => assert_eq!(json, false),
            HomeStateValue::FanActivity(..) => assert_eq!(json, "medium"),
            _ => (),
        }
    }
    Ok(())
}

#[test]
fn invalid_temperature_does_not_block_heating_changes_or_restart() -> Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let now = t!(now);
    let (mut history, _) = HomeStateHistory::restore(db.clone(), t!(25 hours ago))?;
    history.record(&snapshot(now, now, 12.5, 42));
    history.record(&snapshot(now, now, f64::NAN, 43));
    let saved: i64 = db.for_reading()?.query_row(
        "SELECT count(*) FROM home_state WHERE json_extract(value, '$.trigger_id') = 43",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(saved, 1);
    drop(history);
    HomeStateHistory::restore(db, t!(25 hours ago))?;
    Ok(())
}

#[test]
fn restores_active_point_and_ordered_changes_with_last_write_winning_ties() -> Result<()> {
    let (_file, db) = crate::test_support::test_database()?;
    let cutoff = t!(25 hours ago);
    let (mut history, empty) = HomeStateHistory::restore(db.clone(), cutoff)?;
    let id = Temperature::Outside.into();
    assert!(empty.get_latest(id).is_none());
    let old = t!(30 hours ago);
    let active = t!(26 hours ago);
    let recent = t!(1 hours ago);
    for (time, value) in [(old, 1.), (active, 2.), (recent, 3.), (recent, 4.)] {
        history.record(&snapshot(time, time, value, 42));
    }
    drop(history);
    let (_, restored) = HomeStateHistory::restore(db, cutoff)?;
    let frame = restored.data_frame(id, old).unwrap();
    assert_eq!(
        frame
            .iter()
            .map(|p| (p.timestamp.unix_micros(), p.value.clone()))
            .collect::<Vec<_>>(),
        [(active, 2.), (recent, 4.)].map(|(time, v)| (
            time.unix_micros(),
            HomeStateValue::Temperature(Temperature::Outside, DegreeCelsius(v))
        ))
    );
    let mode = HeatingControlMode::HeatingZone(HeatingZone::Bedroom).into();
    assert_eq!(restored.get_latest(mode).unwrap().timestamp.unix_micros(), old.unix_micros());
    Ok(())
}
