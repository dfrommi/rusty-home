mod heating;
pub use heating::*;

use crate::core::time::DateTime;
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualObservation {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: Option<String>,
    pub value: Value,
    pub unit: Option<String>,
    pub context: Option<Value>,
    #[serde(skip_deserializing)]
    pub sender: String,
    #[serde(default = "DateTime::now")]
    pub timestamp: DateTime,
}

#[derive(Debug, Clone)]
pub struct ManualObservationEvent {
    pub observation: ManualObservation,
    pub heating_total: Option<HeatingTotal>,
}

#[derive(Debug)]
pub struct InvalidObservation(pub &'static str);
impl std::fmt::Display for InvalidObservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for InvalidObservation {}
