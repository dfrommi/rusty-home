use std::fmt::Display;

use serde::{Deserialize, Serialize};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Serialize, Deserialize)]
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

impl From<&FanSpeed> for f64 {
    fn from(value: &FanSpeed) -> Self {
        match value {
            FanSpeed::Off => 0.0,
            FanSpeed::Low => 2.0,
            FanSpeed::Medium => 3.0,
            FanSpeed::High => 4.0,
        }
    }
}

impl From<f64> for FanSpeed {
    fn from(value: f64) -> Self {
        if value > 3.0 {
            FanSpeed::High
        } else if value > 2.0 {
            FanSpeed::Medium
        } else if value > 1.0 {
            FanSpeed::Low
        } else {
            FanSpeed::Off
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_state_keeps_historical_speed_codes() {
        for (speed, code) in [
            (FanSpeed::Off, 0.0),
            (FanSpeed::Low, 2.0),
            (FanSpeed::Medium, 3.0),
            (FanSpeed::High, 4.0),
        ] {
            assert_eq!(f64::from(&speed), code);
            assert_eq!(FanSpeed::from(code), speed);
        }
    }
}
