use crate::{
    core::timeseries::DataPoint,
    home_state::{HeatingMode, HomeStateId, HomeStateValue},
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
        HomeStateValue::HeatingActive(_, v)
        | HomeStateValue::HeatingPermitted(_, v)
        | HomeStateValue::HeatingRequired(_, v) => default_with(v.into()),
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

        HomeStateValue::ValveOpeningAdjustment(_, v) => {
            use crate::home_state::AdjustmentDirection::*;
            let value = match v {
                MustIncrease => 2.0,
                ShouldIncrease => 1.0,
                MustDecrease => -2.0,
                ShouldDecrease => -1.0,
                MustOff => -4.0,
                Hold => 0.0,
            };

            default_with(value)
        }
        HomeStateValue::TargetHeatingMode(_, v) => {
            //::variants not possible because of manual parameters
            let modes_and_values = vec![
                ("energy_saving", v == HeatingMode::EnergySaving),
                ("comfort", v == HeatingMode::Comfort),
                ("sleep", v == HeatingMode::Sleep),
                ("away", v == HeatingMode::Away),
                ("manual", matches!(v, HeatingMode::Manual { .. })),
                ("off", matches!(v, HeatingMode::Off { .. })),
            ];

            let mut metrics: Vec<_> = modes_and_values
                .into_iter()
                .map(|(mode, value)| Metric {
                    id: metric_id(&home_state_id, "", vec![MetricLabel::EnumVariant(mode.to_string())]),
                    timestamp,
                    value: if value { 1.0 } else { 0.0 },
                })
                .collect();
            if let HeatingMode::Manual { temperature, .. } = v {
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
            home_state::TargetHeatingMode,
        };
        let metrics = |mode| {
            to_metrics(DataPoint::new(
                HomeStateValue::TargetHeatingMode(TargetHeatingMode::HeatingZone(HeatingZone::Bedroom), mode),
                t!(now),
            ))
        };
        let manual = metrics(HeatingMode::Manual {
            temperature: DegreeCelsius(20.5),
            trigger_id: 42.into(),
        });
        let automatic = metrics(HeatingMode::Comfort);
        assert_eq!(automatic.len(), 6);
        assert_eq!(manual.len(), 7);
        assert_eq!(manual[6].id.name, "target_heating_mode_manual_temperature");
        assert_eq!(manual[6].value, 20.5);
        assert!(
            manual[6]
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
