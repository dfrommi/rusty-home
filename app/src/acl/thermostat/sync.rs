use std::time::Duration;

use infrastructure::EventListener;
use tokio::time::{Interval, MissedTickBehavior};
use tracing::Level;

use crate::{
    core::{domain::Radiator, math::round_to_one_decimal, unit::DegreeCelsius},
    home_state::{HomeStateClient, Temperature},
};

use super::ThermostatClient;

pub struct ThermostatSyncRunner {
    temperatures: EventListener<(Temperature, DegreeCelsius)>,
    home_state: HomeStateClient,
    refresh: Interval,
}

impl ThermostatSyncRunner {
    pub fn new(temperatures: EventListener<(Temperature, DegreeCelsius)>, home_state: HomeStateClient) -> Self {
        // Refresh even unchanged temperatures to prevent fallback to the TRV sensor.
        let mut refresh = tokio::time::interval(Duration::from_secs(15 * 60));
        refresh.set_missed_tick_behavior(MissedTickBehavior::Skip);
        Self {
            temperatures,
            home_state,
            refresh,
        }
    }

    pub async fn run(mut self, client: ThermostatClient) {
        while let Some(updates) = self.next_updates().await {
            for (radiator, temperature) in updates {
                Self::send(&client, radiator, temperature).await;
            }
        }
    }

    async fn next_updates(&mut self) -> Option<Vec<(Radiator, DegreeCelsius)>> {
        tokio::select! {
            change = self.temperatures.recv() => {
                let (id, value) = change?;
                Some(Radiator::variants().iter().copied()
                    .filter(|r| r.room_temperature() == id)
                    .map(|r| (r, value)).collect())
            }
            _ = self.refresh.tick() => {
                let snapshot = self.home_state.snapshot();
                Some(Radiator::variants().iter().copied().filter_map(|r| {
                    let point = snapshot.as_ref()?.get(r.room_temperature())?;
                    Some((r, point.value))
                }).collect())
            }
        }
    }

    #[tracing::instrument(level = Level::TRACE, name = "thermostat_set_temperature", skip_all)]
    async fn send(client: &ThermostatClient, radiator: Radiator, temperature: DegreeCelsius) {
        let temperature = DegreeCelsius(round_to_one_decimal(temperature.0));
        tracing::debug!(%radiator, %temperature, "External temperature update");
        if let Err(error) = client.set_external_temperature(radiator, temperature).await {
            tracing::error!(%radiator, "Failed to publish external temperature: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::timeseries::{DataFrame, DataPoint},
        home_state::{HomeStateValue, StateCalculationResult, StateSnapshot},
        t,
    };
    use tokio::time::Instant;

    #[tokio::test(start_paused = true)]
    async fn refreshes_both_living_room_valves_at_startup_and_every_fifteen_minutes() -> anyhow::Result<()> {
        let id = Radiator::LivingRoomBig.room_temperature();
        let value = DegreeCelsius(21.0);
        let frame = DataFrame::new([DataPoint::new(HomeStateValue::Temperature(id, value), t!(1 hours ago))]);
        let snapshot = StateSnapshot::new(StateCalculationResult::new(t!(now), [(id.into(), frame)].into()));
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        let mut runner = ThermostatSyncRunner::new(rx, HomeStateClient::with_snapshot(snapshot));
        let expected = vec![(Radiator::LivingRoomBig, value), (Radiator::LivingRoomSmall, value)];
        let start = Instant::now();
        assert_eq!(runner.next_updates().await, Some(expected.clone()));
        tx.try_send((Radiator::Bedroom.room_temperature(), value))?;
        assert_eq!(runner.next_updates().await, Some(vec![(Radiator::Bedroom, value)]));
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert_eq!(runner.next_updates().await, Some(expected));
        assert_eq!(start.elapsed(), Duration::from_secs(900));
        Ok(())
    }
}
