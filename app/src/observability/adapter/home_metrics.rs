use crate::{
    core::timeseries::DataPoint,
    home_state::{ControlMode, HomeStateId, HomeStateValue, PanelWarmth, RadiatorAction, RadiatorReason, Scenario},
    observability::domain::{Metric, MetricId, MetricLabel},
    t,
};

pub fn to_metrics(dp: DataPoint<HomeStateValue>) -> Vec<Metric> {
    let home_state_id = HomeStateId::from(&dp.value);
    let timestamp = dp.timestamp;

    let default_with = |v: f64| {
        vec![Metric {
            id: MetricId::from(&home_state_id),
            timestamp,
            value: v,
        }]
    };

    match dp.value {
        HomeStateValue::AbsoluteHumidity(_, v) => default_with(f64::from(&v)),
        HomeStateValue::AllergenIndex(_, v) => default_with(f64::from(&v)),
        HomeStateValue::ColdAirComingIn(_, v) => default_with(v.into()),
        HomeStateValue::CompletionTime(_, v) => default_with(v.unix_millis() as f64),
        HomeStateValue::DewPoint(_, v) => default_with(f64::from(&v)),
        HomeStateValue::FeltTemperature(_, v) => default_with(f64::from(&v)),
        HomeStateValue::IsRunning(_, v) => default_with(v.into()),
        HomeStateValue::Occupancy(_, v) => default_with(f64::from(&v)),
        HomeStateValue::Opened(_, v) => default_with(v.into()),
        HomeStateValue::ParticulateMatter(_, v) => default_with(f64::from(&v)),
        HomeStateValue::Resident(_, v) => default_with(v.into()),
        HomeStateValue::RiskOfMould(_, v) => default_with(v.into()),
        HomeStateValue::Ventilation(_, v) => default_with(v.into()),
        HomeStateValue::EnergySaving(_, v) => default_with(v.into()),
        HomeStateValue::FanActivity(_, v) => default_with(super::fan_speed_metric(v)),
        HomeStateValue::ValveOpening(_, v) => default_with(f64::from(&v)),
        HomeStateValue::HeatingActive(_, v) => default_with(v.into()),
        HomeStateValue::DewPointMargin(_, v) => default_with(v.into()),
        HomeStateValue::MoistureExposure(_, v) => vec![Metric {
            id: metric_id(&home_state_id, "minutes", vec![]),
            timestamp,
            value: v.as_minutes_f64(),
        }],
        HomeStateValue::PowerAvailable(_, v) => default_with(v.into()),
        HomeStateValue::Presence(_, v) => default_with(v.into()),
        HomeStateValue::RelativeHumidity(_, v) => default_with(f64::from(&v)),
        HomeStateValue::ThermostatSetPoint(_, v) | HomeStateValue::HeatingSetPoint(_, v) => {
            vec![
                Metric {
                    id: metric_id(&home_state_id, "min", vec![]),
                    timestamp,
                    value: f64::from(v.from()),
                },
                Metric {
                    id: metric_id(&home_state_id, "max", vec![]),
                    timestamp,
                    value: f64::from(v.to()),
                },
            ]
        }
        HomeStateValue::Temperature(_, v) => default_with(f64::from(&v)),
        HomeStateValue::TemperatureChange(_, v) => [
            ("1m", t!(1 minutes)),
            ("10m", t!(10 minutes)),
            ("15m", t!(15 minutes)),
            ("1h", t!(1 hours)),
        ]
        .into_iter()
        .map(|(suffix, duration)| Metric {
            id: metric_id(&home_state_id, suffix, vec![]),
            timestamp,
            value: f64::from(v.per(duration)),
        })
        .collect(),

        HomeStateValue::HeatingScenario(_, v) => {
            use crate::home_state::{BedroomScenario, KitchenScenario, LivingRoomScenario, OfficeScenario};
            match v {
                Scenario::Bedroom(s) => variants(&home_state_id, timestamp, s, BedroomScenario::variants()),
                Scenario::LivingRoom(s) => variants(&home_state_id, timestamp, s, LivingRoomScenario::variants()),
                Scenario::Kitchen(s) => variants(&home_state_id, timestamp, s, KitchenScenario::variants()),
                Scenario::Office(s) => variants(&home_state_id, timestamp, s, OfficeScenario::variants()),
                Scenario::Bathroom => variants(&home_state_id, timestamp, v, &[Scenario::Bathroom]),
            }
        }
        HomeStateValue::PanelWarmthDemand(_, v) => variants(&home_state_id, timestamp, v, PanelWarmth::variants()),
        HomeStateValue::HeatingAction(_, v) => variants(&home_state_id, timestamp, v, RadiatorAction::variants()),
        HomeStateValue::HeatingReason(_, v) => variants(&home_state_id, timestamp, v, RadiatorReason::variants()),
        HomeStateValue::HeatingControlMode(_, v) => {
            let modes_and_values = [
                ("auto", v == ControlMode::Auto),
                ("manual", matches!(v, ControlMode::Manual { .. })),
                ("off", matches!(v, ControlMode::Off { .. })),
            ];

            let mut metrics: Vec<_> = modes_and_values
                .into_iter()
                .map(|(mode, value)| Metric {
                    id: metric_id(&home_state_id, "", vec![MetricLabel::EnumVariant(mode.to_string())]),
                    timestamp,
                    value: if value { 1.0 } else { 0.0 },
                })
                .collect();
            if let ControlMode::Manual { temperature, .. } = v {
                metrics.push(Metric {
                    id: metric_id(&home_state_id, "manual_temperature", vec![]),
                    timestamp,
                    value: temperature.0,
                });
            }
            metrics
        }
    }
}

// Emit zero for inactive values so the previous scenario or reason does not linger.
fn variants<T: std::fmt::Debug + Eq>(
    id: &HomeStateId,
    timestamp: crate::core::time::DateTime,
    active: T,
    all: &[T],
) -> Vec<Metric> {
    all.iter()
        .map(|variant| Metric {
            id: metric_id(id, "", vec![MetricLabel::EnumVariant(format!("{variant:?}"))]),
            timestamp,
            value: f64::from(variant == &active),
        })
        .collect()
}

fn metric_id(state: &HomeStateId, suffix: &str, extra_tags: Vec<MetricLabel>) -> MetricId {
    let external_id = state.ext_id();

    let name = if suffix.is_empty() {
        external_id.type_name().to_string()
    } else {
        format!("{}_{}", external_id.type_name(), suffix)
    };
    let labels = {
        let mut common_tags = super::get_common_tags(&external_id);
        common_tags.extend(extra_tags);
        common_tags
    };

    MetricId { name, labels }
}

impl From<&HomeStateId> for MetricId {
    fn from(state: &HomeStateId) -> Self {
        let external_id = state.ext_id();

        MetricId {
            name: external_id.type_name().to_string(),
            labels: super::get_common_tags(&external_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{domain::Radiator, unit::Percent},
        home_state::ValveOpening,
    };

    #[test]
    fn exports_manual_temperature_only_during_manual_mode() {
        use crate::{
            core::{domain::HeatingZone, unit::DegreeCelsius},
            home_state::HeatingControlMode,
        };
        let metrics = |mode| {
            to_metrics(DataPoint::new(
                HomeStateValue::HeatingControlMode(HeatingControlMode::HeatingZone(HeatingZone::Bedroom), mode),
                t!(now),
            ))
        };
        let manual = metrics(ControlMode::Manual {
            temperature: DegreeCelsius(20.5),
            trigger_id: 42.into(),
        });
        let automatic = metrics(ControlMode::Auto);
        assert_eq!(automatic.len(), 3);
        assert_eq!(manual.len(), 4);
        assert_eq!(manual[3].id.name, "heating_control_mode_manual_temperature");
        assert_eq!(manual[3].value, 20.5);
        assert!(
            manual[3]
                .id
                .labels
                .contains(&MetricLabel::Variant("heating_zone::bedroom".into()))
        );
    }

    #[test]
    fn configured_opening_has_its_own_valve_opening_item() {
        let dp = DataPoint::new(
            HomeStateValue::ValveOpening(ValveOpening::Configured(Radiator::Bedroom), Percent(35.0)),
            t!(now),
        );
        let metrics = to_metrics(dp.clone());

        assert_eq!(metrics.len(), 1);
        assert_eq!(metrics[0].id.name, "valve_opening");
        assert!(
            metrics[0]
                .id
                .labels
                .contains(&MetricLabel::Variant("configured::bedroom".into()))
        );
        assert_eq!(metrics[0].value, 35.0);
        assert_eq!(metrics[0].timestamp, dp.timestamp);
    }
}
