mod action;
mod context;
mod planner;
mod resource_plan;

pub use action::{HomeAction, RuleResult};
pub use context::RuleEvaluationContext;
use infrastructure::EventListener;
pub use resource_plan::resource_plans;

use crate::{
    command::CommandClient,
    home_state::{HomeStateClient, SnapshotUpdated, StateSnapshot},
    trigger::TriggerClient,
};

#[cfg(test)]
pub use planner::decide;
use planner::plan_for_home;

pub struct AutomationModule {
    home_state_rx: EventListener<SnapshotUpdated>,
    home_state: HomeStateClient,
    command_client: CommandClient,
    trigger_client: TriggerClient,
}

impl AutomationModule {
    pub fn new(
        home_state_rx: EventListener<SnapshotUpdated>,
        home_state: HomeStateClient,
        command_client: CommandClient,
        trigger_client: TriggerClient,
    ) -> Self {
        Self {
            home_state_rx,
            home_state,
            command_client,
            trigger_client,
        }
    }

    pub async fn run(mut self) {
        let mut timer = tokio::time::interval(std::time::Duration::from_secs(30));
        // Planning reconciles the latest state. Missed ticks are stale and must not create a recovery burst.
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut activations = Default::default();
        // Finish planning outside select! so another event cannot cancel a command.
        while let Some(snapshot) = next_snapshot(&mut self.home_state_rx, &self.home_state, &mut timer).await {
            if let Err(error) =
                plan_for_home(&snapshot, &self.command_client, &self.trigger_client, &mut activations).await
            {
                tracing::error!("Error during planning: {:?}", error);
            }
        }
    }
}

async fn next_snapshot(
    updates: &mut EventListener<SnapshotUpdated>,
    home_state: &HomeStateClient,
    timer: &mut tokio::time::Interval,
) -> Option<StateSnapshot> {
    loop {
        tokio::select! {
            biased;
            _ = timer.tick() => {}
            event = updates.recv() => { event?; }
        }
        // Drain only the pending backlog. New arrivals must not starve planning.
        for _ in 0..updates.len() {
            let _ = updates.try_recv();
        }
        if let Some(snapshot) = home_state.snapshot() {
            return Some(snapshot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{home_state::StateCalculationResult, t};
    use tokio::time::{Duration, Instant};

    #[tokio::test(start_paused = true)]
    async fn backlog_and_due_timer_produce_one_plan_for_the_latest_state() {
        let start = Instant::now();
        let mut timer = tokio::time::interval(Duration::from_secs(30));
        let (tx, mut rx) = tokio::sync::mpsc::channel(5);
        let now = t!(now);
        let client =
            HomeStateClient::with_snapshot(StateSnapshot::new(StateCalculationResult::new(now, Default::default())));
        for _ in 0..5 {
            assert!(tx.try_send(SnapshotUpdated).is_ok());
        }
        assert_eq!(
            next_snapshot(&mut rx, &client, &mut timer).await.map(|s| s.timestamp()),
            Some(now)
        );
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert!(next_snapshot(&mut rx, &client, &mut timer).await.is_some());
        assert_eq!(start.elapsed(), Duration::from_secs(30));
        drop(tx);
        assert!(next_snapshot(&mut rx, &client, &mut timer).await.is_none());
    }
}
