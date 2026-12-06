use tokio::sync::mpsc;

use crate::{
    acl::thermostat::ThermostatReport,
    core::{
        domain::Radiator,
        timeseries::DataPoint,
        unit::{DegreeCelsius, Percent},
    },
    device_state::{
        DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue, HeatingDemand, HeatingDemandLimit,
        HeatingEnabled, SetPoint, Temperature,
        adapter::{IncomingData, IncomingDataSource},
    },
};

const AVAILABILITY_SOURCE: &str = "Z2M";

pub struct ThermostatIncomingDataSource {
    reports: mpsc::Receiver<ThermostatReport>,
    device_ids: Vec<String>,
}

impl ThermostatIncomingDataSource {
    pub fn new(reports: mpsc::Receiver<ThermostatReport>, device_ids: Vec<String>) -> Self {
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
                Temperature::ThermostatOnDevice(radiator),
                DegreeCelsius(report.local_temperature),
            ),
            report.last_seen,
        )
        .into(),
        DataPoint::new(
            DeviceStateValue::Temperature(
                Temperature::ThermostatExternalInput(radiator),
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

    let (setpoint_lower, setpoint_upper, demand_upper, heating_demand) = heating_ids(radiator);

    if let Some(mode) = report.system_mode.as_deref() {
        result.push(
            DataPoint::new(
                DeviceStateValue::HeatingEnabled(HeatingEnabled::Radiator(radiator), mode == "heat"),
                report.last_seen,
            )
            .into(),
        );
    }

    let is_off = report.system_mode.as_deref() == Some("off");
    let (setpoint_lower_value, setpoint_upper_value) = if is_off {
        (DegreeCelsius(0.0), DegreeCelsius(0.0))
    } else {
        (
            DegreeCelsius(report.occupied_heating_setpoint + report.temperature_accuracy),
            DegreeCelsius(report.occupied_heating_setpoint),
        )
    };
    result.push(
        DataPoint::new(
            DeviceStateValue::SetPoint(setpoint_upper, setpoint_upper_value),
            report.last_seen,
        )
        .into(),
    );
    result.push(
        DataPoint::new(
            DeviceStateValue::SetPoint(setpoint_lower, setpoint_lower_value),
            report.last_seen,
        )
        .into(),
    );

    let max_valve_position = report.heating_valve_position.or(report.valve_opening_degree);
    if let Some(max_valve_position) = max_valve_position {
        result.push(
            DataPoint::new(
                DeviceStateValue::HeatingDemandLimit(demand_upper, Percent(max_valve_position).clamp()),
                report.last_seen,
            )
            .into(),
        );
    }

    if let (Some(running_state), Some(max_valve_position)) = (report.running_state, max_valve_position) {
        let heating_demand_value = match running_state.as_str() {
            "idle" => Some(0.0),
            "heat" => Some(max_valve_position),
            _ => None,
        };
        if let Some(value) = heating_demand_value {
            result.push(
                DataPoint::new(
                    DeviceStateValue::HeatingDemand(heating_demand, Percent(value).clamp()),
                    report.last_seen,
                )
                .into(),
            );
        }
    }

    result
}

fn heating_ids(radiator: Radiator) -> (SetPoint, SetPoint, HeatingDemandLimit, HeatingDemand) {
    match radiator {
        Radiator::LivingRoomBig => (
            SetPoint::LivingRoomBigLower,
            SetPoint::LivingRoomBig,
            HeatingDemandLimit::LivingRoomBigUpper,
            HeatingDemand::LivingRoomBig,
        ),
        Radiator::LivingRoomSmall => (
            SetPoint::LivingRoomSmallLower,
            SetPoint::LivingRoomSmall,
            HeatingDemandLimit::LivingRoomSmallUpper,
            HeatingDemand::LivingRoomSmall,
        ),
        Radiator::Bedroom => (
            SetPoint::BedroomLower,
            SetPoint::Bedroom,
            HeatingDemandLimit::BedroomUpper,
            HeatingDemand::Bedroom,
        ),
        Radiator::Kitchen => (
            SetPoint::KitchenLower,
            SetPoint::Kitchen,
            HeatingDemandLimit::KitchenUpper,
            HeatingDemand::Kitchen,
        ),
        Radiator::RoomOfRequirements => (
            SetPoint::RoomOfRequirementsLower,
            SetPoint::RoomOfRequirements,
            HeatingDemandLimit::RoomOfRequirementsUpper,
            HeatingDemand::RoomOfRequirements,
        ),
        Radiator::Bathroom => (
            SetPoint::BathroomLower,
            SetPoint::Bathroom,
            HeatingDemandLimit::BathroomUpper,
            HeatingDemand::Bathroom,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::time::DateTime;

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
            valve_opening_degree: Some(35.0),
            heating_valve_position: None,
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
                    .any(|value| matches!(value, DeviceStateValue::HeatingDemandLimit(_, Percent(35.0))))
            );
        }
    }

    #[test]
    fn heating_enabled_comes_from_reported_mode_not_active_demand() {
        for radiator in Radiator::variants() {
            for mode in ["heat", "off", "unexpected"] {
                for running_state in ["idle", "heat"] {
                    let mut report = report(*radiator);
                    report.system_mode = Some(mode.to_owned());
                    report.running_state = Some(running_state.to_owned());
                    let values = values(report);
                    assert!(values.contains(&DeviceStateValue::HeatingEnabled(
                        HeatingEnabled::Radiator(*radiator),
                        mode == "heat",
                    )));
                }
            }
        }
    }

    #[test]
    fn missing_mode_does_not_invent_heating_enabled_feedback() {
        let mut report = report(Radiator::Kitchen);
        report.system_mode = None;

        assert!(
            !values(report)
                .iter()
                .any(|value| matches!(value, DeviceStateValue::HeatingEnabled(_, _)))
        );
    }
}
