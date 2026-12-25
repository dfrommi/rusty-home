use crate::{
    core::timeseries::DataPoint,
    device_state::{CurrentPowerUsage, DeviceStateId, DeviceStateValue, TotalEnergyConsumption},
};

use super::{Metric, MetricId, MetricLabel};

pub fn to_metrics(dp: DataPoint<DeviceStateValue>) -> Vec<Metric> {
    let state = DeviceStateId::from(&dp.value);
    let metric = Metric {
        id: MetricId::from(&state),
        value: metric_value(&dp.value),
        timestamp: dp.timestamp,
    };
    if let DeviceStateId::TotalRadiatorConsumption(consumption) = state {
        let mut scaled = metric.clone();
        scaled.id.name.push_str("_scaled");
        scaled.value *= consumption.scaling_factor();
        vec![metric, scaled]
    } else {
        vec![metric]
    }
}

fn metric_value(value: &DeviceStateValue) -> f64 {
    match value {
        DeviceStateValue::AllergenIndex(_, v) => v.into(),
        DeviceStateValue::CurrentPowerUsage(_, v) => v.into(),
        DeviceStateValue::FanActivity(_, speed) => super::fan_speed_metric(*speed),
        DeviceStateValue::EffectiveValveOpening(_, v) => v.into(),
        DeviceStateValue::ValveOpeningLimit(_, v) => v.into(),
        DeviceStateValue::LightLevel(_, v) => v.into(),
        DeviceStateValue::ParticulateMatter(_, v) => v.into(),
        DeviceStateValue::RelativeHumidity(_, v) => v.into(),
        DeviceStateValue::HeatingSetPoint(_, v) => v.into(),
        DeviceStateValue::Temperature(_, v) => v.into(),
        DeviceStateValue::TotalEnergyConsumption(_, v) => v.into(),
        DeviceStateValue::TotalRadiatorConsumption(_, v) => v.into(),
        DeviceStateValue::CompletionTime(_, v) | DeviceStateValue::LastButtonPress(_, v) => v.unix_millis() as f64,
        DeviceStateValue::EnergySaving(_, v)
        | DeviceStateValue::ThermostatHeating(_, v)
        | DeviceStateValue::ThermostatInHeatMode(_, v)
        | DeviceStateValue::IsRunning(_, v)
        | DeviceStateValue::Opened(_, v)
        | DeviceStateValue::PowerAvailable(_, v)
        | DeviceStateValue::Presence(_, v) => f64::from(*v),
    }
}

impl From<&DeviceStateId> for MetricId {
    fn from(id: &DeviceStateId) -> Self {
        let ext_id = id.ext_id();
        let mut tags = super::get_common_tags(&ext_id);
        tags.extend(get_tags_for_device(id));

        MetricId {
            name: format!("device_{}", ext_id.type_name()),
            labels: tags,
        }
    }
}

pub fn get_tags_for_device(id: &DeviceStateId) -> Vec<MetricLabel> {
    let mut tags = vec![];

    if let Some(friendly_name) = friendly_name(id) {
        tags.push(MetricLabel::FriendlyName(friendly_name.to_owned()));
    }

    tags
}

fn friendly_name(state: &DeviceStateId) -> Option<&'static str> {
    match state {
        DeviceStateId::CurrentPowerUsage(s) => Some(match s {
            CurrentPowerUsage::Fridge => "Kühlschrank",
            CurrentPowerUsage::Dehumidifier => "Blasi",
            CurrentPowerUsage::AppleTv => "Apple TV",
            CurrentPowerUsage::Tv => "TV",
            CurrentPowerUsage::AirPurifier => "Luftfilter",
            CurrentPowerUsage::CouchLight => "Couchlicht",
            CurrentPowerUsage::Dishwasher => "Geschirrspüler",
            CurrentPowerUsage::Kettle => "Wasserkocher",
            CurrentPowerUsage::WashingMachine => "Waschmaschine",
            CurrentPowerUsage::Nuc => "Nuc",
            CurrentPowerUsage::DslModem => "DSL Modem",
            CurrentPowerUsage::InternetGateway => "Internet Gateway",
            CurrentPowerUsage::NetworkSwitch => "Network Switch",
            CurrentPowerUsage::InfraredHeater => "Infrarot-Heizung",
            CurrentPowerUsage::KitchenMultiPlug => "Küche Arbeitsplatte",
            CurrentPowerUsage::CouchPlug => "Couch-Stecker",
            CurrentPowerUsage::RoomOfRequirementsDesk => "Schreibtisch",
            CurrentPowerUsage::RoomOfRequirementsMonitor => "Monitor",
        }),
        DeviceStateId::TotalEnergyConsumption(s) => Some(match s {
            TotalEnergyConsumption::Fridge => "Kühlschrank",
            TotalEnergyConsumption::Dehumidifier => "Blasi",
            TotalEnergyConsumption::AppleTv => "Apple TV",
            TotalEnergyConsumption::Tv => "TV",
            TotalEnergyConsumption::AirPurifier => "Luftfilter",
            TotalEnergyConsumption::CouchLight => "Couchlicht",
            TotalEnergyConsumption::Dishwasher => "Geschirrspüler",
            TotalEnergyConsumption::Kettle => "Wasserkocher",
            TotalEnergyConsumption::WashingMachine => "Waschmaschine",
            TotalEnergyConsumption::Nuc => "Nuc",
            TotalEnergyConsumption::DslModem => "DSL Modem",
            TotalEnergyConsumption::InternetGateway => "Internet Gateway",
            TotalEnergyConsumption::NetworkSwitch => "Network Switch",
            TotalEnergyConsumption::InfraredHeater => "Infrarot-Heizung",
            TotalEnergyConsumption::KitchenMultiPlug => "Küche Arbeitsplatte",
            TotalEnergyConsumption::CouchPlug => "Couch-Stecker",
            TotalEnergyConsumption::RoomOfRequirementsDesk => "Schreibtisch",
            TotalEnergyConsumption::RoomOfRequirementsMonitor => "Monitor",
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::unit::{FanSpeed, HeatingUnit},
        device_state::TotalRadiatorConsumption,
        t,
    };

    #[test]
    fn fan_activity_keeps_metric_codes() {
        let fan = crate::device_state::FanActivity::BedroomDehumidifier;
        for (speed, code) in [
            (FanSpeed::Off, 0.0),
            (FanSpeed::Low, 2.0),
            (FanSpeed::Medium, 3.0),
            (FanSpeed::High, 4.0),
        ] {
            assert_eq!(metric_value(&DeviceStateValue::FanActivity(fan, speed)), code);
        }
    }

    #[test]
    fn radiator_exports_raw_and_scaled_readings_with_the_same_labels() {
        let radiator = TotalRadiatorConsumption::Bedroom;
        let reading = DeviceStateValue::TotalRadiatorConsumption(radiator, HeatingUnit(100.0));
        let metrics = to_metrics(DataPoint::new(reading, t!(now)));
        let [raw, scaled] = metrics.as_slice() else {
            panic!("expected two readings")
        };
        assert_eq!(raw.id.name, "device_total_radiator_consumption");
        assert_eq!(raw.value, 100.0);
        assert_eq!(scaled.id.name, "device_total_radiator_consumption_scaled");
        assert_eq!(scaled.id.labels, raw.id.labels);
        assert_eq!(scaled.timestamp, raw.timestamp);
        assert_eq!(scaled.value, 100.0 * radiator.scaling_factor());
    }
}
