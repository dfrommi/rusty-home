use std::collections::HashMap;

use anyhow::Context;
use infrastructure::MqttSender;
use tokio::sync::{Mutex, RwLock, mpsc};

use crate::core::{domain::Radiator, unit::DegreeCelsius};

use super::{
    ThermostatReport, ThermostatTarget,
    adapter::{ThermostatSettings, send_external_temperature, send_target},
};

pub struct ThermostatService {
    sender: MqttSender,
    states: RwLock<HashMap<Radiator, ThermostatReport>>,
    operation_locks: HashMap<Radiator, Mutex<()>>,
    report_sender: mpsc::Sender<ThermostatReport>,
}

impl ThermostatService {
    pub fn new(sender: MqttSender, report_sender: mpsc::Sender<ThermostatReport>) -> Self {
        Self {
            sender,
            states: RwLock::new(HashMap::new()),
            operation_locks: Radiator::variants()
                .iter()
                .map(|radiator| (*radiator, Mutex::new(())))
                .collect(),
            report_sender,
        }
    }

    pub async fn handle_report(&self, report: ThermostatReport) -> anyhow::Result<()> {
        self.states.write().await.insert(report.radiator, report.clone());
        self.report_sender
            .send_timeout(report, tokio::time::Duration::from_secs(5))
            .await
            .context("Failed to deliver thermostat report")
    }

    pub async fn current_state(&self, radiator: Radiator) -> Option<ThermostatReport> {
        self.states.read().await.get(&radiator).cloned()
    }

    pub async fn is_reflected(&self, radiator: Radiator, target: &ThermostatTarget) -> anyhow::Result<bool> {
        let operation = self
            .operation_locks
            .get(&radiator)
            .context("Missing thermostat operation lock")?;
        let _guard = operation.lock().await;
        let state = self
            .current_state(radiator)
            .await
            .with_context(|| format!("No thermostat state received yet for {radiator}"))?;

        Ok(target_is_reflected(&state, target))
    }

    pub async fn set_target(&self, radiator: Radiator, target: ThermostatTarget) -> anyhow::Result<()> {
        let operation = self
            .operation_locks
            .get(&radiator)
            .context("Missing thermostat operation lock")?;
        let _guard = operation.lock().await;

        let state = self
            .current_state(radiator)
            .await
            .with_context(|| format!("No thermostat state received yet for {radiator}"))?;

        if target_is_reflected(&state, &target) {
            tracing::debug!(%radiator, running_state = ?state.running_state, external_temperature = state.external_temperature_input, "Thermostat target is reflected; no update needed");
            return Ok(());
        }

        send_target(&self.sender, radiator, &target).await
    }
    pub async fn set_external_temperature(&self, radiator: Radiator, temperature: DegreeCelsius) -> anyhow::Result<()> {
        let operation = self
            .operation_locks
            .get(&radiator)
            .context("Missing thermostat operation lock")?;
        let _guard = operation.lock().await;

        send_external_temperature(&self.sender, radiator, temperature).await
    }
}

fn target_is_reflected(state: &ThermostatReport, target: &ThermostatTarget) -> bool {
    report_matches_target(state, target) || !should_send_target(state, target)
}

fn report_matches_target(state: &ThermostatReport, target: &ThermostatTarget) -> bool {
    let expected = ThermostatSettings::from_target(target);
    let Some(reported) = ThermostatSettings::from_report(state) else {
        return false;
    };
    if expected != reported {
        return false;
    }

    !matches!(
        target,
        ThermostatTarget::Heat {
            start_heating: true,
            ..
        }
    ) || state.running_state.as_deref() == Some("heat")
}

fn should_send_target(state: &ThermostatReport, target: &ThermostatTarget) -> bool {
    match target {
        ThermostatTarget::Heat {
            target_temperature,
            demand,
            start_heating: false,
        } => {
            state.running_state.as_deref() == Some("heat")
                || (demand.0 > 0.0 && state.external_temperature_input < target_temperature.from().0)
        }
        ThermostatTarget::Heat {
            start_heating: true, ..
        }
        | ThermostatTarget::Off => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{range::Range, unit::Percent};

    fn heat_target(start_heating: bool) -> ThermostatTarget {
        ThermostatTarget::Heat {
            target_temperature: Range::new(DegreeCelsius(19.0), DegreeCelsius(20.0)),
            demand: Percent(35.0),
            start_heating,
        }
    }

    fn report(running_state: Option<&str>, external_temperature_input: f64) -> ThermostatReport {
        ThermostatReport {
            radiator: Radiator::Kitchen,
            device_id: String::new(),
            last_seen: crate::t!(now),
            system_mode: None,
            running_state: running_state.map(str::to_owned),
            valve_opening_degree: None,
            heating_valve_position: None,
            occupied_heating_setpoint: 20.0,
            temperature_accuracy: 0.4,
            local_temperature: 20.0,
            external_temperature_input,
        }
    }

    #[test]
    fn reflected_check_matches_device_payload_and_send_policy() {
        let target = heat_target(false);
        let mut state = report(Some("idle"), 22.0);
        state.device_id = "kitchen/radiator_thermostat_sonoff_v2".to_owned();
        state.system_mode = Some("heat".to_owned());
        state.temperature_accuracy = -1.0;
        state.heating_valve_position = Some(35.0);

        assert!(target_is_reflected(&state, &target));

        state.heating_valve_position = Some(40.0);
        assert!(target_is_reflected(&state, &target));

        state.external_temperature_input = 18.0;
        assert!(!target_is_reflected(&state, &target));
    }

    #[test]
    fn passive_limit_updates_are_sent_when_heating_or_when_cold_with_positive_demand() {
        let target = heat_target(false);
        assert!(should_send_target(&report(Some("heat"), 22.0), &target));
        assert!(should_send_target(&report(Some("idle"), 18.9), &target));
        assert!(!should_send_target(&report(Some("idle"), 19.0), &target));
        assert!(!should_send_target(&report(None, 22.0), &target));
    }

    #[test]
    fn zero_demand_does_not_trigger_heat_while_idle() {
        let mut target = heat_target(false);
        let ThermostatTarget::Heat { demand, .. } = &mut target else {
            unreachable!();
        };
        *demand = Percent(0.0);

        assert!(!should_send_target(&report(Some("idle"), 18.0), &target));
        assert!(should_send_target(&report(Some("heat"), 22.0), &target));
    }

    #[test]
    fn explicit_start_and_off_commands_are_not_gated() {
        let state = report(None, 22.0);
        assert!(should_send_target(&state, &heat_target(true)));
        assert!(should_send_target(&state, &ThermostatTarget::Off));
    }
}
