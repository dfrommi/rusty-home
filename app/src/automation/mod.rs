mod action;
mod context;
mod planner;
mod resource_plan;

pub use action::{HomeAction, RuleResult};
pub use context::RuleEvaluationContext;
pub use resource_plan::resource_plans;
use tokio::sync::watch;

use crate::{
    command::CommandClient,
    home_state::{HomeStateClient, StateSnapshot},
    trigger::TriggerClient,
};

#[cfg(test)]
pub use planner::decide;
use planner::plan_for_home;

pub struct AutomationModule {
    home_state: HomeStateClient,
    command_client: CommandClient,
    trigger_client: TriggerClient,
}

impl AutomationModule {
    pub fn new(home_state: HomeStateClient, command_client: CommandClient, trigger_client: TriggerClient) -> Self {
        Self {
            home_state,
            command_client,
            trigger_client,
        }
    }

    pub async fn run(self) {
        let mut activations = Default::default();
        run_plans(self.home_state.into_snapshots(), async move |snapshot| {
            if let Err(error) =
                plan_for_home(&snapshot, &self.command_client, &self.trigger_client, &mut activations).await
            {
                tracing::error!("Error during planning: {:?}", error);
            }
        })
        .await;
    }
}

async fn run_plans(mut snapshots: watch::Receiver<Option<StateSnapshot>>, mut plan: impl AsyncFnMut(StateSnapshot)) {
    let mut timer = tokio::time::interval(std::time::Duration::from_secs(30));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = timer.tick() => {}
            result = snapshots.changed() => if result.is_err() { return; }
        }
        // Consume pending updates even on a tick. Release the watch lock before planning.
        let latest = snapshots.borrow_and_update().clone();
        if let Some(snapshot) = latest {
            // Never race command execution against updates or reconciliation.
            plan(snapshot).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{home_state::StateCalculationResult, t};
    use tokio::time::{Duration, Instant};

    #[tokio::test(start_paused = true)]
    async fn startup_and_due_updates_reconcile_once_then_every_thirty_seconds() {
        let start = Instant::now();
        let (tx, rx) = watch::channel(None);
        tx.send_replace(Some(StateSnapshot::default()));
        let mut drop_tx = Some(tx);
        let mut runs = vec![];
        run_plans(rx, async |_| {
            runs.push(start.elapsed());
            if runs.len() == 2 {
                drop_tx.take();
            }
        })
        .await;
        assert_eq!(runs, [Duration::ZERO, Duration::from_secs(30)]);
    }

    #[tokio::test(start_paused = true)]
    async fn updates_and_missed_ticks_do_not_cancel_a_running_plan() {
        let (tx, rx) = watch::channel(None);
        let (started, mut starts) = tokio::sync::mpsc::unbounded_channel();
        let (release, mut gate) = tokio::sync::oneshot::channel();
        let mut completed = vec![];
        let mut blocked = true;
        let runner = run_plans(rx, async |snapshot| {
            started.send(snapshot.timestamp()).unwrap();
            if blocked {
                blocked = false;
                (&mut gate).await.unwrap();
            }
            completed.push(snapshot.timestamp());
        });
        let first = t!(now);
        let last = t!(in 2 minutes);
        let publisher = async move {
            tokio::task::yield_now().await;
            let publish =
                |time| tx.send_replace(Some(StateSnapshot::new(StateCalculationResult::new(time, Default::default()))));
            publish(first);
            assert_eq!(starts.recv().await, Some(first));
            publish(t!(in 1 minutes));
            tokio::time::sleep(Duration::from_secs(65)).await;
            publish(last);
            release.send(()).unwrap();
            assert_eq!(starts.recv().await, Some(last));
        };
        tokio::join!(runner, publisher);
        assert_eq!(completed, [first, last]);
    }
}
