use crate::{
    command::{
        BuzzDoor, Command, CommandExecutionResult, CommandState, ControlFan, EnergySavingDevice, Fan, Lock,
        NotificationLight, PowerToggle, PushNotify, PushRecipient, SetEnergySaving, SetLightNotification, SetPower,
    },
    home_state::StateSnapshot,
};
mod epaper;
mod homeassistant;
mod lgtv;
pub mod nuki;
mod persistence;
mod tasmota;
mod thermostat;
pub mod z2m;

pub use epaper::EpaperCommandExecutor;
pub use homeassistant::HomeAssistantCommandExecutor;
pub use lgtv::LgTvCommandExecutor;
pub use nuki::NukiCommandExecutor;
pub use persistence::{CommandExecution, CommandExecutionRepository};
pub use tasmota::TasmotaCommandExecutor;
pub use thermostat::ThermostatCommandExecutor;
pub use z2m::Z2mCommandExecutor;

pub struct CommandDispatcher {
    tasmota: TasmotaCommandExecutor,
    z2m: Z2mCommandExecutor,
    lgtv: LgTvCommandExecutor,
    nuki: NukiCommandExecutor,
    homeassistant: HomeAssistantCommandExecutor,
    hue: crate::client::HueClient,
    thermostat: ThermostatCommandExecutor,
    epaper: EpaperCommandExecutor,
}

impl CommandDispatcher {
    pub fn new(
        tasmota: TasmotaCommandExecutor,
        z2m: Z2mCommandExecutor,
        lgtv: LgTvCommandExecutor,
        nuki: NukiCommandExecutor,
        homeassistant: HomeAssistantCommandExecutor,
        hue: crate::client::HueClient,
        thermostat: ThermostatCommandExecutor,
        epaper: EpaperCommandExecutor,
    ) -> Self {
        Self {
            tasmota,
            z2m,
            lgtv,
            nuki,
            homeassistant,
            hue,
            thermostat,
            epaper,
        }
    }

    pub async fn command_state(&self, command: &Command, snapshot: &StateSnapshot) -> anyhow::Result<CommandState> {
        match command {
            Command::SetHeating(command) => Ok(if self.thermostat.is_reflected(command).await? {
                CommandState::Reflected
            } else {
                CommandState::NotReflected
            }),
            Command::SetPower(command) => command.command_state(snapshot),
            Command::DisplayNotification(command) => Ok(command.command_state()),
            Command::PushNotify(command) => command.command_state(snapshot),
            Command::SetLightNotification(command) => command.command_state(snapshot),
            Command::SetEnergySaving(command) => command.command_state(snapshot),
            Command::ControlFan(command) => command.command_state(snapshot),
            Command::BuzzDoor(command) => command.command_state(snapshot),
        }
    }
    pub async fn dispatch(&self, command: &Command) -> anyhow::Result<CommandExecutionResult> {
        match command {
            Command::SetPower(SetPower {
                device: PowerToggle::BedroomAirPurifier,
                power_on,
            }) => {
                self.homeassistant
                    .set_power("switch.zhimi_de_974125313_rmb1_on_p_2_1", *power_on)
                    .await
            }
            Command::SetPower(SetPower {
                device: PowerToggle::InfraredHeater,
                power_on,
            }) => self.tasmota.set_power("irheater", *power_on).await,
            Command::SetPower(SetPower {
                device: PowerToggle::Dehumidifier,
                power_on,
            }) => self.z2m.set_power("bathroom/dehumidifier_plug", *power_on).await,
            Command::SetPower(SetPower {
                device: PowerToggle::LivingRoomTvAmbilight,
                power_on,
            }) => self.lgtv.set_piccap_power(*power_on).await,
            Command::SetHeating(command) => return self.thermostat.set_heating(command).await,
            Command::DisplayNotification(command) => {
                let mac = match command.display {
                    crate::command::Display::Vacation => "00000272B8D43E11",
                };
                self.epaper.show(mac, command).await
            }
            Command::PushNotify(PushNotify::Dismiss(target)) => {
                self.homeassistant.dismiss_push_notification(*target).await
            }
            Command::PushNotify(PushNotify::Show {
                recipient,
                notification,
            }) => {
                self.homeassistant
                    .show_push_notification(*recipient, *notification)
                    .await
            }
            Command::SetLightNotification(SetLightNotification {
                device: NotificationLight::LivingRoom,
                on,
                ..
            }) => {
                let id = "6ea78f0d-1ecf-4b15-aba6-e595e1611861";
                self.hue.set_light_power(id, *on).await?;
                metrics::record_command_execution(metrics::CommandTargetSystem::Hue, id);
                Ok(())
            }
            Command::SetEnergySaving(SetEnergySaving {
                device: EnergySavingDevice::LivingRoomTv,
                on,
            }) => self.lgtv.set_energy_saving(*on).await,
            Command::ControlFan(ControlFan {
                device: Fan::BedroomDehumidifier,
                speed,
            }) => {
                self.homeassistant
                    .set_comfee_fan_speed("humidifier.dehumidifier_34e8", "fan.dehumidifier_34e8_fan", speed)
                    .await
            }
            Command::ControlFan(ControlFan {
                device: Fan::LivingRoomAirPurifier,
                speed,
            }) => {
                self.homeassistant
                    .set_philips_air_purifier_speed("fan.wohnzimmer", speed)
                    .await
            }
            Command::BuzzDoor(BuzzDoor {
                device: Lock::BuildingEntrance,
            }) => self.nuki.open_door("1CC90CCA").await,
        }?;
        Ok(CommandExecutionResult::Executed)
    }
}

fn push_recipient(recipient: PushRecipient) -> &'static str {
    match recipient {
        PushRecipient::Dennis => "mobile_app_jarvis",
        PushRecipient::Sabine => "mobile_app_simi",
    }
}

mod metrics {
    use crate::observability::system_metric_increment;

    #[derive(Clone, Copy, derive_more::Display)]
    pub enum CommandTargetSystem {
        #[display("TASMOTA")]
        Tasmota,
        #[display("Z2M")]
        Z2M,
        #[display("NUKI")]
        Nuki,
        #[display("HUE")]
        Hue,
        #[display("OEPL")]
        OpenEpaperLink,
        #[display("HA")]
        HomeAssistant,
        #[allow(clippy::upper_case_acronyms)]
        #[display("LGTV")]
        LGTV,
    }

    pub fn record_command_execution(system: CommandTargetSystem, device_id: &str) {
        system_metric_increment("command_executed", &[("device_id", device_id), ("system", &system.to_string())]);
    }
}
