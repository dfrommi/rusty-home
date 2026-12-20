use infrastructure::EventListener;

use crate::{
    acl::thermostat::ThermostatReport,
    core::{
        timeseries::DataPoint,
        unit::{DegreeCelsius, Percent},
    },
    device_state::{
        DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue, EffectiveValveOpening, HeatingSetPoint,
        Temperature, ThermostatHeating, ThermostatInHeatMode, ValveOpeningLimit,
        adapter::{IncomingData, IncomingDataSource},
    },
};

const AVAILABILITY_SOURCE: &str = "Z2M";

pub struct ThermostatIncomingDataSource {
    reports: EventListener<ThermostatReport>,
    device_ids: Vec<String>,
}

impl ThermostatIncomingDataSource {
    pub fn new(reports: EventListener<ThermostatReport>, device_ids: Vec<String>) -> Self {
        Self { reports, device_ids }
    }
}

impl IncomingDataSource for ThermostatIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        self.device_ids
            .iter()
            .map(|device_id| DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, device_id))
            .collect()
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        self.reports.recv().await.map(report_to_incoming_data)
    }
}

fn report_to_incoming_data(report: ThermostatReport) -> Vec<IncomingData> {
    let radiator = report.radiator;
    let mut result = vec![
        DataPoint::new(
            DeviceStateValue::Temperature(
                Temperature::ThermostatInternal(radiator),
                DegreeCelsius(report.local_temperature),
            ),
            report.last_seen,
        )
        .into(),
        DataPoint::new(
            DeviceStateValue::Temperature(
                Temperature::ThermostatExternal(radiator),
                DegreeCelsius(report.external_temperature_input),
            ),
            report.last_seen,
        )
        .into(),
        DeviceAvailability {
            item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, report.device_id),
            last_seen: report.last_seen,
            marked_offline: false,
        }
        .into(),
    ];

    if let Some(mode @ ("heat" | "off")) = report.system_mode.as_deref() {
        result.push(
            DataPoint::new(
                DeviceStateValue::ThermostatInHeatMode(ThermostatInHeatMode::Radiator(radiator), mode == "heat"),
                report.last_seen,
            )
            .into(),
        );
    }

    let setpoint_lower_value = DegreeCelsius(report.occupied_heating_setpoint + report.temperature_accuracy);
    let setpoint_upper_value = DegreeCelsius(report.occupied_heating_setpoint);
    result.push(
        DataPoint::new(
            DeviceStateValue::HeatingSetPoint(HeatingSetPoint::Upper(radiator), setpoint_upper_value),
            report.last_seen,
        )
        .into(),
    );
    result.push(
        DataPoint::new(
            DeviceStateValue::HeatingSetPoint(HeatingSetPoint::Lower(radiator), setpoint_lower_value),
            report.last_seen,
        )
        .into(),
    );

    let max_valve_position = report.heating_valve_position;
    if let Some(max_valve_position) = max_valve_position {
        result.push(
            DataPoint::new(
                DeviceStateValue::ValveOpeningLimit(
                    ValveOpeningLimit::Radiator(radiator),
                    Percent(max_valve_position).clamp(),
                ),
                report.last_seen,
            )
            .into(),
        );
    }

    if let Some(state @ ("heat" | "idle")) = report.running_state.as_deref() {
        let heating = state == "heat";
        result.push(
            DataPoint::new(
                DeviceStateValue::ThermostatHeating(ThermostatHeating::Radiator(radiator), heating),
                report.last_seen,
            )
            .into(),
        );
        if let Some(limit) = max_valve_position {
            let opening = if heating { limit } else { 0.0 };
            result.push(
                DataPoint::new(
                    DeviceStateValue::EffectiveValveOpening(
                        EffectiveValveOpening::Radiator(radiator),
                        Percent(opening).clamp(),
                    ),
                    report.last_seen,
                )
                .into(),
            );
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{domain::Radiator, time::DateTime};

    fn values(report: ThermostatReport) -> Vec<DeviceStateValue> {
        report_to_incoming_data(report)
            .into_iter()
            .filter_map(|item| match item {
                IncomingData::StateValue(data_point) => Some(data_point.value),
                IncomingData::ItemAvailability(_) => None,
            })
            .collect()
    }

    fn report(radiator: Radiator) -> ThermostatReport {
        ThermostatReport {
            radiator,
            device_id: "radiator".to_owned(),
            last_seen: DateTime::from_static_iso("2026-01-01T12:00:00Z"),
            system_mode: Some("heat".to_owned()),
            running_state: None,
            heating_valve_position: Some(35.0),
            occupied_heating_setpoint: 20.0,
            temperature_accuracy: -0.4,
            local_temperature: 22.0,
            external_temperature_input: 19.0,
        }
    }

    #[test]
    fn thermostat_reports_only_the_on_amplitude_without_requiring_closing_feedback() {
        for radiator in Radiator::variants() {
            let values = values(report(*radiator));
            assert!(
                values
                    .iter()
                    .any(|value| matches!(value, DeviceStateValue::ValveOpeningLimit(_, Percent(35.0))))
            );
        }
    }

    #[test]
    fn off_keeps_the_reported_frost_protection_band() {
        let mut report = report(Radiator::Kitchen);
        report.system_mode = Some("off".to_owned());
        report.occupied_heating_setpoint = 5.0;
        let values = values(report);
        assert!(values.contains(&DeviceStateValue::HeatingSetPoint(
            HeatingSetPoint::Upper(Radiator::Kitchen),
            DegreeCelsius(5.0)
        )));
        assert!(values.contains(&DeviceStateValue::HeatingSetPoint(
            HeatingSetPoint::Lower(Radiator::Kitchen),
            DegreeCelsius(4.6)
        )));
    }

    #[test]
    fn heat_mode_and_effective_opening_use_independent_report_fields() {
        for radiator in Radiator::variants() {
            for mode in ["heat", "off"] {
                for running_state in ["idle", "heat"] {
                    let mut report = report(*radiator);
                    report.system_mode = Some(mode.to_owned());
                    report.running_state = Some(running_state.to_owned());
                    let values = values(report);
                    assert!(values.contains(&DeviceStateValue::ThermostatHeating(
                        ThermostatHeating::Radiator(*radiator),
                        running_state == "heat",
                    )));
                    assert!(values.contains(&DeviceStateValue::EffectiveValveOpening(
                        EffectiveValveOpening::Radiator(*radiator),
                        Percent(if running_state == "heat" { 35.0 } else { 0.0 }),
                    )));
                    assert!(values.contains(&DeviceStateValue::ThermostatInHeatMode(
                        ThermostatInHeatMode::Radiator(*radiator),
                        mode == "heat",
                    )));
                }
            }
        }
    }

    #[test]
    fn activity_does_not_require_a_mode_or_an_opening_report() {
        for (running, active) in [("heat", true), ("idle", false)] {
            let mut report = report(Radiator::Kitchen);
            report.system_mode = None;
            report.running_state = Some(running.to_owned());
            report.heating_valve_position = None;
            let values = values(report);
            assert!(values.contains(&DeviceStateValue::ThermostatHeating(
                ThermostatHeating::Radiator(Radiator::Kitchen),
                active
            )));
            assert!(!values.iter().any(|v| matches!(
                v,
                DeviceStateValue::ThermostatInHeatMode(..) | DeviceStateValue::EffectiveValveOpening(..)
            )));
        }
    }

    #[test]
    fn missing_and_unrecognized_signals_are_not_off_or_idle() {
        for signal in [None, Some("unexpected".to_owned())] {
            let mut report = report(Radiator::Kitchen);
            report.system_mode = signal.clone();
            report.running_state = signal;
            assert!(!values(report).iter().any(|v| matches!(
                v,
                DeviceStateValue::ThermostatInHeatMode(..) | DeviceStateValue::ThermostatHeating(..)
            )));
        }
    }
}
