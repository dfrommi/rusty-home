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

        let decision = target_decision(&state, target);
        tracing::debug!(
            %radiator, ?target, reported = ?ThermostatSettings::from_report(&state),
            running_state = ?state.running_state, external_temperature = state.external_temperature_input,
            "Thermostat command check for {radiator}: {decision:?}"
        );
        Ok(decision != TargetDecision::Send)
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

        let decision = target_decision(&state, &target);
        if decision != TargetDecision::Send {
            tracing::debug!(%radiator, ?decision, running_state = ?state.running_state, external_temperature = state.external_temperature_input, "Skipping thermostat update");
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetDecision {
    Reflected,
    Suppressed,
    Send,
}

fn target_decision(state: &ThermostatReport, target: &ThermostatTarget) -> TargetDecision {
    if let ThermostatTarget::Heat {
        target_temperature,
        demand,
    } = target
        && state.running_state.as_deref() != Some("heat")
    {
        // A settings write can start an idle TRV, even without a mode change.
        return if demand.0 > 0.0 && state.external_temperature_input <= target_temperature.from().0 {
            TargetDecision::Send
        } else {
            TargetDecision::Suppressed
        };
    }

    if ThermostatSettings::from_report(state) == Some(ThermostatSettings::from_target(target)) {
        TargetDecision::Reflected
    } else {
        TargetDecision::Send
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{range::Range, unit::Percent};

    use TargetDecision::*;

    fn heat_target() -> ThermostatTarget {
        ThermostatTarget::Heat {
            target_temperature: Range::new(DegreeCelsius(19.0), DegreeCelsius(20.0)),
            demand: Percent(35.0),
        }
    }

    fn report(running_state: Option<&str>, external_temperature_input: f64) -> ThermostatReport {
        ThermostatReport {
            radiator: Radiator::Kitchen,
            device_id: "kitchen/radiator_thermostat_sonoff_v2".to_owned(),
            last_seen: crate::t!(now),
            system_mode: Some("heat".to_owned()),
            running_state: running_state.map(str::to_owned),
            heating_valve_position: Some(35.0),
            occupied_heating_setpoint: 20.0,
            temperature_accuracy: -1.0,
            local_temperature: 20.0,
            external_temperature_input,
        }
    }

    #[test]
    fn matching_settings_do_not_prevent_a_start_at_the_lower_bound() {
        for temperature in [18.9, 19.0] {
            assert_eq!(target_decision(&report(Some("idle"), temperature), &heat_target()), Send);
        }
    }

    #[test]
    fn stale_start_and_opening_changes_cannot_restart_idle_heat_inside_the_band() {
        for running in [Some("idle"), None] {
            let mut state = report(running, 19.5);
            assert_eq!(target_decision(&state, &heat_target()), Suppressed);
            state.heating_valve_position = Some(40.0);
            assert_eq!(target_decision(&state, &heat_target()), Suppressed);
            assert_eq!(target_decision(&state, &ThermostatTarget::Off), Send);
        }
    }

    #[test]
    fn running_radiator_only_needs_changed_settings() {
        let mut state = report(Some("heat"), 19.5);
        assert_eq!(target_decision(&state, &heat_target()), Reflected);
        state.heating_valve_position = Some(40.0);
        assert_eq!(target_decision(&state, &heat_target()), Send);
    }

    #[test]
    fn zero_demand_never_starts_idle_heat() {
        let target = ThermostatTarget::Heat {
            target_temperature: Range::new(DegreeCelsius(19.0), DegreeCelsius(20.0)),
            demand: Percent(0.0),
        };
        assert_eq!(target_decision(&report(Some("idle"), 18.0), &target), Suppressed);
    }

    #[test]
    fn off_payload_is_not_repeated_after_confirmation() {
        let mut state = report(Some("idle"), 19.5);
        state.system_mode = Some("off".to_owned());
        state.occupied_heating_setpoint = 7.0;
        state.heating_valve_position = Some(0.0);
        assert_eq!(target_decision(&state, &ThermostatTarget::Off), Reflected);
    }
}
