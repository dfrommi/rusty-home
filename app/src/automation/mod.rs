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
    home_state::{HomeStateEvent, StateSnapshot},
    trigger::TriggerClient,
};

#[cfg(test)]
pub use planner::decide;
use planner::plan_for_home;

pub struct AutomationModule {
    home_state_rx: EventListener<HomeStateEvent>,
    command_client: CommandClient,
    trigger_client: TriggerClient,
}

impl AutomationModule {
    pub fn new(
        home_state_rx: EventListener<HomeStateEvent>,
        command_client: CommandClient,
        trigger_client: TriggerClient,
    ) -> Self {
        Self {
            home_state_rx,
            command_client,
            trigger_client,
        }
    }

    pub async fn run(mut self) {
        let mut timer = tokio::time::interval(std::time::Duration::from_secs(30));
        // Planning reconciles the latest state. Missed ticks are stale and must not create a recovery burst.
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut activations = Default::default();
        let mut last_snapshot: Option<StateSnapshot> = None;
        loop {
            tokio::select! {
                _ = timer.tick() => {
                    if let Some(snapshot) = &last_snapshot
                        && let Err(error) = plan_for_home(snapshot, &self.command_client, &self.trigger_client, &mut activations).await
                    {
                        tracing::error!("Error during planning: {:?}", error);
                    }
                },

                event = self.home_state_rx.recv() => if let Some(HomeStateEvent::SnapshotUpdated(new_snapshot)) = event {
                    if let Err(error) = plan_for_home(&new_snapshot, &self.command_client, &self.trigger_client, &mut activations).await {
                        tracing::error!("Error during planning: {:?}", error);
                    }
                    last_snapshot = Some(new_snapshot);
                },
            };
        }
    }
}
