#![warn(dead_code_pub_in_binary)]

use infrastructure::{Mqtt, SQLiteDatabase, event_channel};

use crate::automation::AutomationModule;
use crate::command::CommandModule;
use crate::frontends::remote::RemoteModule;
use crate::home_state::HomeStateModule;
use crate::runtime::spawn_app_task;
use crate::settings::Settings;

mod acl;
mod automation;
mod client;
mod command;
mod core;
mod device_state;
mod frontends;
mod home_state;
mod observability;
mod runtime;
mod series_catalog;
mod settings;
#[cfg(test)]
mod test_support;
mod trigger;

struct Infrastructure {
    sqlite_database: SQLiteDatabase,
    mqtt_client: Mqtt,
}

#[tokio::main(flavor = "multi_thread")]
#[allow(clippy::expect_used)]
pub async fn main() -> anyhow::Result<()> {
    let settings = Settings::new().expect("Error reading configuration");

    settings.monitoring.init()?;

    let infrastructure = Infrastructure::init(&settings).await?;

    let (energy_tx, energy_rx) = event_channel(1_024, "device_state.energy");
    let (reports_tx, reports_rx) = event_channel(4_096, "device_state.thermostat_reports");
    let (device_changes_tx, device_changes_rx) = tokio::sync::watch::channel(());
    let (trigger_tx, trigger_rx) = event_channel(4_096, "home_state.triggers");
    let (home_changes_tx, home_changes_rx) = event_channel(16_384, "homekit.changes");
    let (temperatures_tx, temperatures_rx) = event_channel(4_096, "thermostat.room_temperatures");
    let (device_updates_tx, device_updates_rx) = event_channel(32_768, "metrics.device_updates");
    let (home_updates_tx, home_updates_rx) = event_channel(65_536, "metrics.home_updates");

    let mqtt = &infrastructure.mqtt_client;
    let tasmota = client::TasmotaClient::new(mqtt, &settings.tasmota.event_topic);
    let z2m = client::Z2mClient::new(mqtt, &settings.z2m.event_topic);
    let lgtv = client::LgTvClient::new(mqtt, &settings.lgtv.base_topic);
    let hue = client::HueClient::new(&settings.hue)?;
    let ha = client::HomeAssistantClient::new(mqtt, &settings.homeassistant)?;

    let (thermostat_module, thermostat_device_ids) =
        acl::thermostat::ThermostatModule::new(z2m.clone(), reports_tx).await?;
    let thermostat_client = thermostat_module.client();

    let device_state_module = device_state::DeviceStateModule::new(
        &tasmota,
        &z2m,
        &lgtv,
        ha.clone(),
        &hue,
        energy_rx,
        &settings.tado,
        settings.device_availability.clone(),
        infrastructure.sqlite_database.clone(),
        reports_rx,
        thermostat_device_ids,
        device_changes_tx,
        device_updates_tx,
    )
    .await?;
    device_state_module.initialize_availability()?;
    let energy_meter = frontends::energy_meter::EnergyMeter::new(infrastructure.sqlite_database.clone(), energy_tx)?;
    if let Err(e) = energy_meter.publish_initial_readings() {
        tracing::error!("Error loading initial state for Energy Reading: {:?}", e);
    }

    let trigger_module = trigger::TriggerModule::new(infrastructure.sqlite_database.clone(), trigger_tx)?;
    let mut home_state_module = HomeStateModule::new(
        infrastructure.sqlite_database.clone(),
        t!(25 hours),
        device_changes_rx,
        trigger_rx,
        trigger_module.client(),
        device_state_module.client(),
        home_updates_tx,
        home_changes_tx,
        temperatures_tx,
    )?;

    series_catalog::sync(&mut *infrastructure.sqlite_database.for_writing()?)?;

    let command_module = CommandModule::new(
        infrastructure.sqlite_database.clone(),
        tasmota,
        z2m.clone(),
        lgtv,
        ha.clone(),
        hue,
        &settings.nuki,
        &settings.epaper,
        thermostat_client,
    )?;

    let automation_module =
        AutomationModule::new(home_state_module.client(), command_module.client(), trigger_module.client());

    let homekit_module = settings
        .homebridge
        .new_runner(
            &infrastructure,
            trigger_module.client(),
            home_changes_rx,
            home_state_module.client(),
        )
        .await;

    let remote_module = RemoteModule::new(&z2m, trigger_module.client()).await?;

    let observability_module = observability::ObservabilityModule::new(
        settings.metrics.victoria_url.clone(),
        device_updates_rx,
        home_updates_rx,
        device_state_module.client(),
    );

    let feedback = frontends::feedback::Feedback::new(infrastructure.sqlite_database.clone())?;
    let http_server_exec = async move {
        settings
            .http_server
            .run_server(move || vec![energy_meter.new_web_service(), feedback.new_web_service()])
            .await
            .expect("HTTP server execution failed");
    };

    let thermostat_home_state = home_state_module.client();
    home_state_module.update_context();

    tracing::info!("Starting main loop");
    let tasks = vec![
        spawn_app_task("device-state", device_state_module.run()),
        spawn_app_task("automation", automation_module.run()),
        spawn_app_task("home-state", home_state_module.run()),
        spawn_app_task("observability", observability_module.run()),
        spawn_app_task("http-server", http_server_exec),
        spawn_app_task("thermostat", thermostat_module.run(temperatures_rx, thermostat_home_state)),
        spawn_app_task("homekit", async move {
            tracing::info!("Starting HomeKit runner");
            homekit_module.run().await;
        }),
        spawn_app_task("remote", async move {
            tracing::info!("Starting remote runner");
            remote_module.run().await;
        }),
    ];
    runtime::supervise(tasks).await
}

impl Infrastructure {
    pub async fn init(settings: &Settings) -> anyhow::Result<Self> {
        let sqlite_database = settings.database.new_sqlite_database()?;
        let mqtt_client = settings.mqtt.new_client().await?;

        Ok(Self {
            sqlite_database,
            mqtt_client,
        })
    }
}
