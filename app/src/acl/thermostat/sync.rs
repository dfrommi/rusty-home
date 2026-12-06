use infrastructure::EventListener;
use tracing::Level;

use crate::{
    core::{domain::Radiator, math::round_to_one_decimal, timeseries::DataPoint, unit::DegreeCelsius},
    home_state::{HomeStateEvent, HomeStateValue},
};

use super::ThermostatClient;

pub(super) struct ThermostatSyncRunner {
    client: ThermostatClient,
    home_state_events: EventListener<HomeStateEvent>,
}

impl ThermostatSyncRunner {
    pub fn new(client: ThermostatClient, home_state_events: EventListener<HomeStateEvent>) -> Self {
        Self {
            client,
            home_state_events,
        }
    }

    pub async fn run(mut self) {
        while let Some(event) = self.home_state_events.recv().await {
            self.handle_home_state_event(&event).await;
        }
    }

    #[tracing::instrument(level = Level::TRACE, name = "thermostat_set_temperature", skip_all)]
    async fn handle_home_state_event(&self, event: &HomeStateEvent) {
        let HomeStateEvent::Changed(DataPoint {
            value: HomeStateValue::Temperature(id, temperature),
            ..
        }) = event
        else {
            return;
        };

        let temperature = DegreeCelsius(round_to_one_decimal(temperature.0));
        for radiator in Radiator::variants()
            .iter()
            .filter(|radiator| radiator.room_temperature() == *id)
        {
            tracing::debug!(radiator = %radiator, %temperature, "External temperature update");

            if let Err(error) = self.client.set_external_temperature(*radiator, temperature).await {
                tracing::error!(radiator = %radiator, "Failed to publish external temperature: {error:#}");
            }
        }
    }
}
