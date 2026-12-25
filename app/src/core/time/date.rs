use super::DateTime;
use std::{fmt, ops::Sub, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Date {
    delegate: chrono::NaiveDate,
}

impl Date {
    pub fn now() -> Self {
        Self {
            delegate: DateTime::now().delegate().date_naive(),
        }
    }
}

impl FromStr for Date {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> anyhow::Result<Self> {
        Ok(Self {
            delegate: value.parse()?,
        })
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.delegate.fmt(f)
    }
}

impl Sub for Date {
    /// Signed calendar days, not elapsed 24-hour periods.
    type Output = i64;

    fn sub(self, rhs: Self) -> i64 {
        (self.delegate - rhs.delegate).num_days()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_days_are_signed_and_include_leap_days() -> anyhow::Result<()> {
        for (start, end, days) in [
            ("2026-03-29", "2026-03-30", 1),
            ("2026-10-25", "2026-10-26", 1),
            ("2024-02-28", "2024-03-01", 2),
        ] {
            let start: Date = start.parse()?;
            let end: Date = end.parse()?;
            assert_eq!(end - start, days);
            assert_eq!(start - end, -days);
        }
        assert!("2026-02-29".parse::<Date>().is_err());
        Ok(())
    }
}
