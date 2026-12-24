use std::fmt::Display;

use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FanSpeed {
    Off,
    Low,
    Medium,
    High,
}

impl FanSpeed {
    pub fn is_off(&self) -> bool {
        self == &FanSpeed::Off
    }

    pub fn is_on(&self) -> bool {
        !self.is_off()
    }
}

impl Display for FanSpeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FanSpeed::Off => write!(f, "off"),
            FanSpeed::Low => write!(f, "low"),
            FanSpeed::Medium => write!(f, "medium"),
            FanSpeed::High => write!(f, "high"),
        }
    }
}
