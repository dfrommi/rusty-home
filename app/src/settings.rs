use config::{Config, ConfigError, Environment, File};
use infrastructure::{DatabaseConfig, HttpServerConfig, MonitoringConfig, MqttConfig};
use serde::Deserialize;

use crate::device_state::DeviceAvailabilityConfig;

#[derive(Debug, Deserialize)]
pub struct Settings {
    pub database: DatabaseConfig,
    pub mqtt: MqttConfig,
    #[serde(default)]
    pub observation_users: Vec<crate::manual_observation::ObservationUser>,
    pub http_server: HttpServerConfig,
    pub monitoring: MonitoringConfig,
    pub homebridge: crate::frontends::homekit::Homekit,
    pub hue: HueSettings,
    pub homeassistant: HomeAssistantSettings,
    pub z2m: Zigbee2MqttSettings,
    pub tasmota: TasmotaSettings,
    pub lgtv: LgtvSettings,
    pub nuki: NukiSettings,
    pub epaper: EpaperSettings,
    pub metrics: MetricsExportSettings,
    pub tado: TadoSettings,
    pub device_availability: DeviceAvailabilityConfig,
}

impl Settings {
    pub fn new() -> Result<Self, ConfigError> {
        let builder = Config::builder()
            .add_source(File::with_name("config.toml"))
            .add_source(Environment::default().separator("_").list_separator(","));

        let s = builder.build()?;
        let settings: Self = s.try_deserialize()?;
        settings.device_availability.validate().map_err(ConfigError::Message)?;
        Ok(settings)
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct HueSettings {
    pub url: String,
    pub key: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct HomeAssistantSettings {
    pub topic_event: String,
    pub url: String,
    pub token: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TasmotaSettings {
    pub event_topic: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct LgtvSettings {
    pub base_topic: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Zigbee2MqttSettings {
    pub event_topic: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct EpaperSettings {
    pub url: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct NukiSettings {
    pub url: String,
    pub token: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MetricsExportSettings {
    pub victoria_url: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TadoSettings {
    pub url: String,
    pub home_id: String,
}
