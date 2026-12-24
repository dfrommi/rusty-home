use std::{collections::HashSet, sync::Arc};

use anyhow::Context as _;
use infrastructure::{EventEmitter, SQLiteDatabase, TraceContext};

use crate::{
    core::time::DateTime,
    t,
    trigger::{
        TriggerEvent, UserTrigger, UserTriggerExecution, UserTriggerId, UserTriggerTarget,
        adapter::db_sqlite::SQLiteTriggerRepository,
    },
};

#[derive(Clone)]
pub struct TriggerClient {
    sqlite_repo: SQLiteTriggerRepository,
    sqlite_db: SQLiteDatabase,
    event_tx: Arc<EventEmitter<TriggerEvent>>,
}

impl TriggerClient {
    pub(super) fn new(
        sqlite_repo: SQLiteTriggerRepository,
        sqlite_db: SQLiteDatabase,
        event_tx: EventEmitter<TriggerEvent>,
    ) -> Self {
        Self {
            sqlite_repo,
            sqlite_db,
            event_tx: Arc::new(event_tx),
        }
    }

    #[tracing::instrument(skip(self))]
    pub fn add_trigger(&self, trigger: UserTrigger) -> anyhow::Result<()> {
        let timestamp = t!(now);
        let correlation_id = TraceContext::current().correlation_id().map(|id| id.to_string());
        let trigger_json = serde_json::to_string(&trigger)?;
        self.sqlite_db
            .for_writing()
            .and_then(|connection| {
                self.sqlite_repo
                    .insert(&connection, &trigger_json, timestamp, correlation_id.as_deref())
            })
            .context("Could not save trigger to SQLite")?;
        self.event_tx.send(TriggerEvent::TriggerAdded);
        Ok(())
    }

    pub fn get_latest_triggers(&self) -> anyhow::Result<Vec<UserTriggerExecution>> {
        let now = t!(now);
        let since = now - t!(48 hours);
        let connection = self.sqlite_db.for_reading()?;
        let triggers = self.sqlite_repo.created_between(&connection, since, now)?;
        let mut seen_targets = HashSet::new();
        Ok(triggers
            .into_iter()
            .filter(|execution| seen_targets.insert(execution.target()))
            .map(|mut execution| {
                execution.active_from = execution.active_from.filter(|from| *from <= now);
                execution
            })
            .collect())
    }

    pub fn get_latest_trigger(&self, target: &UserTriggerTarget) -> anyhow::Result<Option<UserTriggerExecution>> {
        let now = t!(now);
        let connection = self.sqlite_db.for_reading()?;
        let mut execution = self.sqlite_repo.latest_for_target(&connection, target, now)?;

        if let Some(execution) = &mut execution {
            execution.active_from = execution.active_from.filter(|active_from| *active_from <= now);
        }

        Ok(execution)
    }

    pub fn update_active_triggers(&self, snapshot_time: DateTime, active: &[UserTriggerId]) -> anyhow::Result<()> {
        let from = t!(now);
        let mut connection = self.sqlite_db.for_writing()?;
        let transaction = connection.transaction()?;
        if !active.is_empty() {
            self.sqlite_repo.set_active_from_if_unset(&transaction, active, from)?;
        }
        self.sqlite_repo
            .disable_before_except(&transaction, snapshot_time, active)?;
        transaction.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trigger::{OnOffDevice, TriggerModule, UserTrigger, UserTriggerTarget};
    use rusqlite::params;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct TestFile(PathBuf);

    impl TestFile {
        fn new() -> anyhow::Result<Self> {
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("rusty-home-triggers-{}-{id}.sqlite", std::process::id()));
            fs::File::create_new(&path)?;
            Ok(Self(path))
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[tokio::test]
    async fn trigger_is_saved_and_lifecycle_uses_sqlite_ids() -> anyhow::Result<()> {
        let file = TestFile::new()?;
        let db = SQLiteDatabase::open(&file.0)?;
        let (tx, mut events) = infrastructure::event_channel(8, "test");
        let module = TriggerModule::new(db.clone(), tx)?;
        let client = module.client();
        let now = DateTime::from_static_iso("2026-03-10T12:00:00.123456Z");
        let start = now + t!(1 minutes);
        let stop = now + t!(2 minutes);
        let trigger = UserTrigger::DevicePower {
            device: OnOffDevice::InfraredHeater,
            on: true,
        };
        db.for_writing()?.execute(
            "INSERT INTO user_trigger (id, trigger, timestamp_us) VALUES (500, ?1, ?2)",
            params![serde_json::to_string(&trigger)?, (now - t!(1 hours)).unix_micros()],
        )?;

        now.eval_timeshifted(async { client.add_trigger(trigger) }).await?;
        let event = tokio::time::timeout(std::time::Duration::from_secs(1), events.recv()).await?;
        assert!(matches!(event, Some(TriggerEvent::TriggerAdded)));
        let latest = now.eval_timeshifted(async { client.get_latest_triggers() }).await?;
        assert_eq!(latest.len(), 1);
        let id = latest[0].id.clone();
        assert_eq!(id.value(), 501);
        assert_eq!(latest[0].timestamp, now);

        for at in [start, stop] {
            at.eval_timeshifted(async { client.update_active_triggers(at, std::slice::from_ref(&id)) })
                .await?;
        }
        client.update_active_triggers(stop, &[])?;
        client.update_active_triggers(stop + t!(1 minutes), &[])?;

        let target = UserTriggerTarget::DevicePower(OnOffDevice::InfraredHeater);
        let latest = stop
            .eval_timeshifted(async { client.get_latest_trigger(&target) })
            .await?
            .ok_or_else(|| anyhow::anyhow!("Missing latest trigger at stop time"))?;
        assert_eq!(latest.id, id);
        assert_eq!(latest.active_from, Some(start));
        assert_eq!(latest.active_until, Some(stop));

        let rows: Vec<(i64, bool, bool)> = db
            .for_reading()?
            .prepare("SELECT id, active_from_us IS NULL, active_until_us IS NULL FROM user_trigger ORDER BY id")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        assert_eq!(rows, vec![(500, true, false), (501, false, false)]);
        Ok(())
    }

    #[tokio::test]
    async fn failed_expiry_rolls_back_execution_start() -> anyhow::Result<()> {
        let file = TestFile::new()?;
        let db = SQLiteDatabase::open(&file.0)?;
        let (tx, _events) = infrastructure::event_channel(8, "test");
        let client = TriggerModule::new(db.clone(), tx)?.client();
        for on in [true, false] {
            client.add_trigger(UserTrigger::DevicePower {
                device: OnOffDevice::InfraredHeater,
                on,
            })?;
        }
        let latest = client.get_latest_triggers()?.remove(0);
        db.for_writing()?.execute_batch(
            "CREATE TRIGGER reject_expiry BEFORE UPDATE OF active_until_us ON user_trigger
             BEGIN SELECT RAISE(ABORT, 'reject expiry'); END;",
        )?;
        let err = client
            .update_active_triggers(latest.timestamp + t!(1 minutes), &[latest.id])
            .unwrap_err();
        assert!(err.to_string().contains("reject expiry"));
        assert_eq!(client.get_latest_triggers()?[0].active_from, None);
        Ok(())
    }

    #[tokio::test]
    async fn latest_trigger_is_targeted_all_time_and_as_of_the_requested_time() -> anyhow::Result<()> {
        let file = TestFile::new()?;
        let db = SQLiteDatabase::open(&file.0)?;
        let (tx, _events) = infrastructure::event_channel(8, "test");
        let module = TriggerModule::new(db.clone(), tx)?;
        let client = module.client();
        let now = DateTime::from_static_iso("2026-03-10T12:00:00Z");
        let active_from = now + t!(1 minutes);
        let active_until = now + t!(2 minutes);
        let old_until = now - t!(4 days);

        let old_target = UserTriggerTarget::DevicePower(OnOffDevice::Dehumidifier);
        let heater_target = UserTriggerTarget::DevicePower(OnOffDevice::InfraredHeater);
        let old_trigger = serde_json::to_string(&UserTrigger::DevicePower {
            device: OnOffDevice::Dehumidifier,
            on: true,
        })?;
        let heater_on = serde_json::to_string(&UserTrigger::DevicePower {
            device: OnOffDevice::InfraredHeater,
            on: true,
        })?;
        let heater_off = serde_json::to_string(&UserTrigger::DevicePower {
            device: OnOffDevice::InfraredHeater,
            on: false,
        })?;
        {
            let connection = db.for_writing()?;
            for (id, trigger, timestamp, from, until) in [
                (1, old_trigger.as_str(), now - t!(5 days), None, Some(old_until)),
                (10, heater_on.as_str(), now, None, None),
                (11, heater_off.as_str(), now, Some(active_from), Some(active_until)),
                (12, heater_on.as_str(), now + t!(5 minutes), None, None),
            ] {
                connection.execute(
                    "INSERT INTO user_trigger (id, trigger, timestamp_us, active_from_us, active_until_us)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        id,
                        trigger,
                        timestamp.unix_micros(),
                        from.map(|datetime| datetime.unix_micros()),
                        until.map(|datetime| datetime.unix_micros())
                    ],
                )?;
            }
        }

        for (at, id, from, until, active) in [
            (now, 11, None, Some(active_until), true),
            (active_from, 11, Some(active_from), Some(active_until), true),
            (active_until, 11, Some(active_from), Some(active_until), false),
            (now + t!(3 minutes), 11, Some(active_from), Some(active_until), false),
            (now + t!(6 minutes), 12, None, None, true),
        ] {
            at.eval_timeshifted(async {
                let single = client
                    .get_latest_trigger(&heater_target)?
                    .context("Missing heater trigger")?;
                let latest = client.get_latest_triggers()?;
                assert_eq!(latest.len(), 1);
                for trigger in [&single, &latest[0]] {
                    assert_eq!(trigger.id.value(), id);
                    assert_eq!(trigger.active_from, from);
                    assert_eq!(trigger.active_until, until);
                    assert_eq!(trigger.is_active(), active);
                }
                anyhow::Ok(())
            })
            .await?;
        }

        let old = now
            .eval_timeshifted(async { client.get_latest_trigger(&old_target) })
            .await?
            .ok_or_else(|| anyhow::anyhow!("Missing old trigger"))?;
        assert_eq!(old.id.value(), 1);
        assert_eq!(old.active_until, Some(old_until));

        Ok(())
    }

    #[tokio::test]
    async fn failed_sqlite_insert_does_not_make_trigger_visible_or_emit_event() -> anyhow::Result<()> {
        let file = TestFile::new()?;
        let db = SQLiteDatabase::open(&file.0)?;
        let (tx, mut events) = infrastructure::event_channel(8, "test");
        let module = TriggerModule::new(db.clone(), tx)?;
        let client = module.client();
        let trigger = UserTrigger::DevicePower {
            device: OnOffDevice::InfraredHeater,
            on: true,
        };
        db.for_writing()?.execute_batch(
            "CREATE TRIGGER reject_insert BEFORE INSERT ON user_trigger BEGIN SELECT RAISE(ABORT, 'test'); END;",
        )?;

        assert!(client.add_trigger(trigger.clone()).is_err());
        assert!(client.get_latest_triggers()?.is_empty());
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(10), events.recv())
                .await
                .is_err()
        );

        db.for_writing()?.execute_batch("DROP TRIGGER reject_insert;")?;
        client.add_trigger(trigger)?;
        assert!(matches!(events.recv().await, Some(TriggerEvent::TriggerAdded)));
        assert_eq!(client.get_latest_triggers()?.len(), 1);
        Ok(())
    }

    #[tokio::test]
    async fn latest_trigger_list_filters_future_and_invalid_rows() -> anyhow::Result<()> {
        let file = TestFile::new()?;
        let db = SQLiteDatabase::open(&file.0)?;
        let (tx, _events) = infrastructure::event_channel(8, "test");
        let module = TriggerModule::new(db.clone(), tx)?;
        let client = module.client();
        let now = DateTime::from_static_iso("2026-03-10T12:00:00Z");
        let start = now - t!(30 minutes);
        let expired = now - t!(10 minutes);
        let trigger = serde_json::to_string(&UserTrigger::DevicePower {
            device: OnOffDevice::InfraredHeater,
            on: true,
        })?;
        {
            let connection = db.for_writing()?;
            for (id, timestamp, until, json) in [
                (1, now - t!(2 hours), Some(expired), trigger.as_str()),
                (2, now - t!(5 minutes), None, r#"{"type":"removed_trigger"}"#),
                (3, now + t!(1 minutes), None, trigger.as_str()),
                (4, now - t!(2 hours), Some(start - t!(1 minutes)), trigger.as_str()),
            ] {
                connection.execute(
                    "INSERT INTO user_trigger (id, trigger, timestamp_us, active_until_us) VALUES (?1, ?2, ?3, ?4)",
                    params![id, json, timestamp.unix_micros(), until.map(|dt| dt.unix_micros())],
                )?;
            }
        }
        now.eval_timeshifted(async {
            let latest = client.get_latest_triggers()?;
            assert_eq!(latest.len(), 1);
            assert_eq!(latest[0].id.value(), 4);
            assert_eq!(latest[0].active_until, Some(start - t!(1 minutes)));
            assert!(!latest[0].is_active());
            Ok(())
        })
        .await
    }
}
