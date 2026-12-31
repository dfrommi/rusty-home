use super::{InvalidObservation, ManualObservation};
use crate::core::{domain::Radiator, time::DateTime};
use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum EnergyMeterTarget {
    Heating(Radiator),
}

#[derive(Debug, Clone)]
pub struct HeatingTotal {
    pub radiator: Radiator,
    pub value: f64,
    pub timestamp: DateTime,
}

#[derive(Debug, Clone, Copy)]
pub struct HeatingReading {
    pub value: f64,
    pub timestamp: DateTime,
    pub year_end: bool,
}

#[derive(Serialize)]
pub struct HeatingStatus {
    pub name: Radiator,
    pub last_value: Option<f64>,
    pub last_timestamp: Option<DateTime>,
    pub year_end_required: bool,
    pub year_end_year: Option<i32>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct HeatingContext {
    #[serde(default)]
    year_end: bool,
}

pub struct HeatingHistory {
    pub latest: Option<HeatingReading>,
    pub closed_total: f64,
}

impl HeatingHistory {
    // A closed year advances the next open period even before its first regular reading.
    fn pending_year(&self, now: DateTime) -> Option<i32> {
        let last = self.latest?;
        let open = last.timestamp.year() + i32::from(last.year_end);
        (open < now.year()).then_some(open)
    }

    pub fn status(&self, radiator: Radiator, now: DateTime) -> HeatingStatus {
        let year_end_year = self.pending_year(now);
        HeatingStatus {
            name: radiator,
            last_value: self.latest.map(|r| r.value),
            last_timestamp: self.latest.map(|r| r.timestamp),
            year_end_required: year_end_year.is_some(),
            year_end_year,
        }
    }

    pub fn prepare(
        &self,
        radiator: Radiator,
        observation: &ManualObservation,
        now: DateTime,
    ) -> Result<(HeatingReading, HeatingTotal), InvalidObservation> {
        let value = observation
            .value
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .ok_or(InvalidObservation("Expected a non-negative heating value"))?;
        let context = observation
            .context
            .clone()
            .map(serde_json::from_value::<HeatingContext>)
            .transpose()
            .map_err(|_| InvalidObservation("Invalid heating context"))?
            .unwrap_or_default();
        let year_end = context.year_end;
        let pending = self.pending_year(now);
        if observation.timestamp.year() != now.year() || observation.timestamp > now {
            return Err(InvalidObservation(
                "Heating readings must be from the current year and not in the future",
            ));
        }
        let timestamp = match (pending, year_end) {
            (Some(_), false) => return Err(InvalidObservation("Year-end reading required")),
            (None, true) => return Err(InvalidObservation("No year-end reading due")),
            (Some(year), true) if year == now.year() - 1 => {
                DateTime::end_of_year(year).ok_or(InvalidObservation("Invalid year"))?
            }
            (Some(_), true) => return Err(InvalidObservation("Older year-end missing; check meter history")),
            (None, false) => observation.timestamp,
        };
        if let Some(last) = self.latest
            && (timestamp < last.timestamp || (!last.year_end && value < last.value))
        {
            return Err(InvalidObservation("Heating readings cannot move backwards"));
        }
        let total = self.closed_total + value;
        if !total.is_finite() {
            return Err(InvalidObservation("Invalid cumulative heating value"));
        }
        Ok((
            HeatingReading {
                value,
                timestamp,
                year_end,
            },
            HeatingTotal {
                radiator,
                value: total,
                timestamp,
            },
        ))
    }
}
