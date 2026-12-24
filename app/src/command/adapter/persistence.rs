use anyhow::{Context, ensure};
use infrastructure::SQLiteDatabase;
use moka::future::Cache;
use rusqlite::{Connection, params};

use crate::{
    command::{Command, CommandTarget},
    core::{id::ExternalId, time::DateTime},
    t,
    trigger::UserTriggerId,
};

#[derive(Debug, Clone)]
pub struct CommandExecution {
    pub command: Command,
    pub created: DateTime,
}

pub struct CommandExecutionRepository {
    db: SQLiteDatabase,
    last_executions: Cache<CommandTarget, CommandExecution>,
}

impl CommandExecutionRepository {
    pub async fn new(db: SQLiteDatabase) -> anyhow::Result<Self> {
        let executions = {
            let connection = db.for_writing()?;
            connection.execute_batch(include_str!("command_execution.sql"))?;
            load_latest(&connection)?
        };
        let last_executions = Cache::builder().build();
        for execution in executions {
            last_executions.insert(execution.command.target(), execution).await;
        }
        Ok(Self { db, last_executions })
    }

    pub async fn latest_for(&self, target: &CommandTarget) -> Option<CommandExecution> {
        self.last_executions.get(target).await
    }

    pub async fn record_execution(
        &self,
        command: &Command,
        source: &ExternalId,
        trigger: Option<&UserTriggerId>,
    ) -> anyhow::Result<()> {
        let created = t!(now);
        let target = command.target();
        self.last_executions
            .insert(
                target.clone(),
                CommandExecution {
                    command: command.clone(),
                    created,
                },
            )
            .await;
        let payload = serde_json::to_string(command)?;
        ensure!(
            serde_json::from_str::<Command>(&payload)? == *command,
            "Command did not round-trip through JSON"
        );
        self.db.for_writing()?.execute(
            "INSERT INTO command_execution (timestamp_us, target, command, source, user_trigger_id) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![created.unix_micros(), target.ext_id().to_string(), payload, source.to_string(), trigger.map(UserTriggerId::value)],
        )?;
        Ok(())
    }
}

fn load_latest(connection: &Connection) -> anyhow::Result<Vec<CommandExecution>> {
    // Insertion order matches the cache even when the clock moves backwards.
    let mut statement = connection.prepare(
        "SELECT id, target, command, timestamp_us FROM command_execution
         WHERE id IN (SELECT max(id) FROM command_execution GROUP BY target)",
    )?;
    let mut rows = statement.query([])?;
    let mut executions = Vec::new();
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let target: String = row.get(1)?;
        match parse_execution(&target, &row.get::<_, String>(2)?, row.get(3)?) {
            Ok(execution) => executions.push(execution),
            Err(error) => tracing::warn!(id, %target, %error, "Ignoring invalid latest command execution"),
        }
    }
    Ok(executions)
}

fn parse_execution(target: &str, payload: &str, timestamp: i64) -> anyhow::Result<CommandExecution> {
    let command: Command = serde_json::from_str(payload)?;
    ensure!(command.target().ext_id().to_string() == target, "Command target mismatch");
    let created = DateTime::try_from_unix_micros(timestamp).context("Invalid execution timestamp")?;
    Ok(CommandExecution { command, created })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        command::{PowerToggle, PushNotify, PushNotifyTarget, PushRecipient, SetPower},
        test_support::test_database,
    };

    #[tokio::test]
    async fn restart_restores_latest_success_per_target_without_replaying_older_rows() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let repo = CommandExecutionRepository::new(db.clone()).await?;
        let source = ExternalId::new_static("rule", "test");
        let power = |power_on| {
            Command::SetPower(SetPower {
                device: PowerToggle::Dehumidifier,
                power_on,
            })
        };
        let dismiss = Command::PushNotify(PushNotify::Dismiss(PushNotifyTarget::WindowOpened(PushRecipient::Dennis)));
        let now = DateTime::from_static_iso("2025-01-01T12:00:00Z");
        repo.record_execution(&power(true), &source, None).await?;
        now.eval_timeshifted(repo.record_execution(&power(false), &source, Some(&42.into())))
            .await?;
        repo.record_execution(&dismiss, &source, None).await?;
        let restored = CommandExecutionRepository::new(db.clone()).await?;
        let latest = restored.latest_for(&power(true).target()).await.unwrap();
        assert_eq!(latest.command, power(false));
        assert_eq!(latest.created, now);
        let count: i64 = db.for_reading()?.query_row(
            "SELECT count(*) FROM command_execution WHERE source='rule::test'",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(count, 3);
        assert_eq!(
            db.for_writing()?
                .execute("UPDATE command_execution SET command='invalid' WHERE user_trigger_id=42", [])?,
            1
        );
        let restored = CommandExecutionRepository::new(db).await?;
        assert!(restored.latest_for(&power(true).target()).await.is_none());
        assert_eq!(restored.latest_for(&dismiss.target()).await.unwrap().command, dismiss);
        Ok(())
    }

    #[tokio::test]
    async fn failed_write_keeps_in_memory_guard() -> anyhow::Result<()> {
        let (_file, db) = test_database()?;
        let repo = CommandExecutionRepository::new(db.clone()).await?;
        db.for_writing()?.execute("DROP TABLE command_execution", [])?;
        let command = Command::SetPower(SetPower {
            device: PowerToggle::Dehumidifier,
            power_on: true,
        });
        assert!(
            repo.record_execution(&command, &ExternalId::new_static("rule", "test"), None)
                .await
                .is_err()
        );
        assert_eq!(repo.latest_for(&command.target()).await.unwrap().command, command);
        Ok(())
    }
}
