mod adapter;
mod client;
mod domain;

pub use client::TriggerClient;

use crate::{core::time::DateTime, t, trigger::adapter::db_sqlite::SQLiteTriggerRepository};
pub use domain::*;
use infrastructure::{EventEmitter, SQLiteDatabase};

#[derive(Debug, Clone)]
pub enum TriggerEvent {
    TriggerAdded,
}

#[derive(Debug, Clone)]
pub struct UserTriggerExecution {
    pub id: UserTriggerId,
    pub trigger: UserTrigger,
    pub timestamp: DateTime,
    pub active_from: Option<DateTime>,
    pub active_until: Option<DateTime>,
}

impl UserTriggerExecution {
    pub fn target(&self) -> UserTriggerTarget {
        self.trigger.target()
    }

    pub fn is_active(&self) -> bool {
        let now = t!(now);
        match self.active_until {
            Some(active_until) => self.is_created_in_the_past(now) && now < active_until,
            None => self.is_created_in_the_past(now),
        }
    }

    pub fn execution_started(&self) -> bool {
        let now = t!(now);
        match self.active_from {
            Some(active_from) => self.is_created_in_the_past(now) && now >= active_from,
            None => false,
        }
    }

    //Trigger in DB but timeshift is still before it was created
    fn is_created_in_the_past(&self, now: DateTime) -> bool {
        self.timestamp <= now
    }
}

pub struct TriggerModule {
    client: TriggerClient,
}

impl TriggerModule {
    pub fn new(sqlite_db: SQLiteDatabase, events: EventEmitter<TriggerEvent>) -> anyhow::Result<Self> {
        let sqlite_repo = {
            let connection = sqlite_db.for_writing()?;
            SQLiteTriggerRepository::new(&connection)?
        };
        Ok(Self {
            client: TriggerClient::new(sqlite_repo, sqlite_db, events),
        })
    }

    pub fn client(&self) -> TriggerClient {
        self.client.clone()
    }
}
