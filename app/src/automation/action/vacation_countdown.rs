use super::{Rule, RuleEvaluationContext, RuleResult};
use crate::{
    command::{Display, DisplayContent, DisplayNotification},
    core::time::Date,
};
use std::env;

#[derive(Debug, Clone, r#macro::Id)]
pub struct VacationCountdown(pub Display);

impl Rule for VacationCountdown {
    fn evaluate(&self, _: &RuleEvaluationContext) -> anyhow::Result<RuleResult> {
        Ok(self.countdown(env::var("NEXT_VACATION")))
    }
}

impl VacationCountdown {
    fn countdown(&self, setting: Result<String, env::VarError>) -> RuleResult {
        let vacation = match setting {
            Ok(value) => value.parse::<Date>().ok(),
            Err(env::VarError::NotPresent) => {
                tracing::info!("NEXT_VACATION is not set; skipping vacation countdown");
                return RuleResult::Skip;
            }
            Err(env::VarError::NotUnicode(_)) => None,
        };
        let Some(vacation) = vacation else {
            tracing::warn!("Invalid NEXT_VACATION; expected YYYY-MM-DD");
            return RuleResult::Skip;
        };

        tracing::info!("Next vacation is set to {vacation}");
        let days = vacation - Date::now();
        if days < 0 {
            return RuleResult::Skip;
        }
        RuleResult::Execute(
            DisplayNotification {
                display: self.0,
                content: DisplayContent::VacationCountdown { days: days as u32 },
                checkin_interval: None,
            }
            .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{command::Command, core::time::DateTime, t};

    #[tokio::test]
    async fn vacation_uses_local_calendar_days() {
        let rule = VacationCountdown(Display::Vacation);
        let today = DateTime::end_of_year(2026).unwrap();
        for (setting, now, expected) in [
            ("2027-01-07", today.at(t!(23:59)), 7),
            ("2027-01-01", today.at(t!(23:59)), 1),
            ("2027-01-01", today.on_next_day().at(t!(0:00)), 0),
        ] {
            let result = now.eval_timeshifted(async { rule.countdown(Ok(setting.into())) }).await;
            let RuleResult::Execute(command) = result else {
                panic!("expected a countdown")
            };
            assert_eq!(
                command,
                Command::DisplayNotification(DisplayNotification {
                    display: Display::Vacation,
                    content: DisplayContent::VacationCountdown { days: expected },
                    checkin_interval: None,
                })
            );
        }
    }

    #[tokio::test]
    async fn absent_invalid_and_expired_vacations_allow_lower_priority_rules() {
        let rule = VacationCountdown(Display::Vacation);
        let now = DateTime::end_of_year(2026).unwrap();
        for setting in [
            Err(env::VarError::NotPresent),
            Ok("2027-02-29".into()),
            Ok("2026-12-30".into()),
        ] {
            let result = now.eval_timeshifted(async { rule.countdown(setting) }).await;
            assert!(matches!(result, RuleResult::Skip));
        }
    }
}
