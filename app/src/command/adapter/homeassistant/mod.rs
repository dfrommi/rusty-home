use super::metrics::*;
use crate::client::homeassistant::{HomeAssistantClient, notification, progress_notification};
use crate::command::{LightSignal, PushNotification, PushNotifyTarget, PushRecipient, WashingMachineState};
use crate::core::unit::{FanAirflow, FanSpeed};
use crate::t;

const PUSH_TAG_WINDOW_OPENED: &str = "window_opened";
const PUSH_TAG_WASHING_MACHINE: &str = "washing_machine";

pub struct HomeAssistantCommandExecutor {
    client: HomeAssistantClient,
}

impl HomeAssistantCommandExecutor {
    pub fn new(client: HomeAssistantClient) -> Self {
        Self { client }
    }

    pub async fn dismiss_push_notification(&self, target: PushNotifyTarget) -> anyhow::Result<()> {
        let service = super::push_recipient(target.recipient());

        let tag = match target {
            PushNotifyTarget::WindowOpened(_) => PUSH_TAG_WINDOW_OPENED,
            PushNotifyTarget::WashingMachine(_) => PUSH_TAG_WASHING_MACHINE,
        };

        self.client.clear_notification(service, tag).await?;
        record_executed(service);
        Ok(())
    }

    pub async fn show_push_notification(&self, recipient: PushRecipient, push: PushNotification) -> anyhow::Result<()> {
        let service = super::push_recipient(recipient);

        let payload = match push {
            PushNotification::WindowOpened => {
                notification("Fenster offen", "Mindestens ein Fenster ist offen", PUSH_TAG_WINDOW_OPENED)
            }
            PushNotification::WashingMachine(state) => washing_machine_notification_payload(&state),
        };

        self.client.notify(service, payload).await?;
        record_executed(service);
        Ok(())
    }

    pub async fn set_power(&self, id: &str, power_on: bool) -> anyhow::Result<()> {
        self.client.set_power("switch", id, power_on).await?;
        record_executed(id);
        Ok(())
    }

    pub async fn set_light_notification(&self, id: &str, _signal: LightSignal, on: bool) -> anyhow::Result<()> {
        self.client.set_power("light", id, on).await?;
        record_executed(id);
        Ok(())
    }

    pub async fn set_comfee_fan_speed(
        &self,
        humidifier_id: &str,
        fan_id: &str,
        airflow: &FanAirflow,
    ) -> anyhow::Result<()> {
        match airflow {
            FanAirflow::Off => self.client.set_power("humidifier", humidifier_id, false).await?,
            FanAirflow::Forward(fan_speed) => {
                let fan_preset = match fan_speed {
                    FanSpeed::Low => "Low",
                    FanSpeed::Medium => "Medium",
                    FanSpeed::High => "High",
                };

                self.client.set_power("humidifier", humidifier_id, true).await?;
                record_executed(humidifier_id);

                self.client.fan_preset("set_preset_mode", fan_id, fan_preset).await?;
                record_executed(fan_id);
            }
        };

        Ok(())
    }

    pub async fn set_philips_air_purifier_speed(&self, id: &str, airflow: &FanAirflow) -> anyhow::Result<()> {
        match airflow {
            FanAirflow::Off => self.client.set_power("fan", id, false).await?,
            FanAirflow::Forward(speed) => {
                self.client
                    .fan_preset("turn_on", id, philips_air_purifier_preset(speed))
                    .await?
            }
        }
        record_executed(id);
        Ok(())
    }
}

fn record_executed(id: &str) {
    CommandMetric::Executed {
        device_id: id.to_string(),
        system: CommandTargetSystem::HomeAssistant,
    }
    .record();
}

fn washing_machine_notification_payload(state: &WashingMachineState) -> serde_json::Value {
    let message = notification("Wäsche fertig", "Die Wäsche ist fertig", PUSH_TAG_WASHING_MACHINE);
    let icon = "mdi:washing-machine";
    match state {
        WashingMachineState::Done => progress_notification(message, icon, 100, 100, None),
        WashingMachineState::InProgress {
            started_at,
            estimated_end,
        } => {
            let now = t!(now);
            let started_at = *started_at;
            let estimated_end = (*estimated_end)
                .max(now + t!(2 minutes))
                .max(started_at + t!(100 seconds));
            let now = now.unix_seconds();
            let started_at = started_at.unix_seconds();
            let estimated_end = estimated_end.unix_seconds();
            let range = (estimated_end - started_at).max(100);
            progress_notification(message, icon, (now - started_at).clamp(0, range), range, Some(estimated_end))
        }
    }
}

fn philips_air_purifier_preset(speed: &FanSpeed) -> &'static str {
    match speed {
        FanSpeed::Low => "speed_1",
        FanSpeed::Medium => "speed_2",
        FanSpeed::High => "speed_3",
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::core::time::{DateTime, Duration};
    use serde_json::json;
    #[test]
    fn maps_philips_air_purifier_command_speed_presets() {
        assert_eq!(philips_air_purifier_preset(&FanSpeed::Low), "speed_1");
        assert_eq!(philips_air_purifier_preset(&FanSpeed::Medium), "speed_2");
        assert_eq!(philips_air_purifier_preset(&FanSpeed::High), "speed_3");
    }

    #[tokio::test]
    async fn washing_machine_progress_reflects_elapsed_time_before_estimated_end() {
        let now = DateTime::from_static_iso("2025-01-01T12:00:00Z");
        let payload = now
            .eval_timeshifted(async {
                washing_machine_notification_payload(&WashingMachineState::InProgress {
                    started_at: now - Duration::minutes(10),
                    estimated_end: now + Duration::minutes(15),
                })
            })
            .await;

        assert_eq!(payload["data"]["progress"], json!(600));
        assert_eq!(payload["data"]["progress_max"], json!(1500));
    }

    #[tokio::test]
    async fn washing_machine_progress_uses_a_safe_future_end_for_a_past_estimate() {
        let now = DateTime::from_static_iso("2025-01-01T12:00:00Z");
        let payload = now
            .eval_timeshifted(async {
                washing_machine_notification_payload(&WashingMachineState::InProgress {
                    started_at: now - Duration::minutes(10),
                    estimated_end: now - Duration::minutes(1),
                })
            })
            .await;

        assert_eq!(payload["data"]["when"], json!((now + Duration::minutes(2)).unix_seconds()));
        assert_eq!(payload["data"]["progress"], json!(600));
        assert_eq!(payload["data"]["progress_max"], json!(720));
    }

    #[tokio::test]
    async fn sends_indicator_show_and_dismiss_to_provided_light() {
        let mut server = mockito::Server::new_async().await;
        let on = server
            .mock("POST", "/api/services/light/turn_on")
            .match_body(mockito::Matcher::Json(json!({"entity_id": ["light.hue_go"]})))
            .with_status(200)
            .expect(1)
            .create_async()
            .await;
        let off = server
            .mock("POST", "/api/services/light/turn_off")
            .match_body(mockito::Matcher::Json(json!({"entity_id": ["light.hue_go"]})))
            .with_status(200)
            .expect(1)
            .create_async()
            .await;
        let executor = HomeAssistantCommandExecutor::new(
            HomeAssistantClient::new(
                &infrastructure::Mqtt::new("ha-test").await,
                &crate::settings::HomeAssistantSettings {
                    topic_event: "events".into(),
                    url: server.url(),
                    token: "token".into(),
                },
            )
            .unwrap(),
        );
        executor
            .set_light_notification("light.hue_go", LightSignal::WindowOpened, true)
            .await
            .unwrap();
        executor
            .set_light_notification("light.hue_go", LightSignal::WindowOpened, false)
            .await
            .unwrap();

        on.assert_async().await;
        off.assert_async().await;
    }
}
