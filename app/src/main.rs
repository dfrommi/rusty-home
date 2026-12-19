#![warn(dead_code_pub_in_binary)]

use infrastructure::{EventBus, Mqtt, SQLiteDatabase};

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
mod settings;
mod trigger;

struct Infrastructure {
    sqlite_database: SQLiteDatabase,
    mqtt_client: Mqtt,
}

#[tokio::main(flavor = "multi_thread")]
#[allow(clippy::expect_used)]
pub async fn main() -> anyhow::Result<()> {
    let settings = Settings::new().expect("Error reading configuration");

    let monitoring = settings.monitoring.init()?;
    let bootstrap_monitoring = monitoring.enter_bootstrap_mode()?;

    let infrastructure = Infrastructure::init(&settings).await?;
    let energy_meter_bus = EventBus::new(64);

    let mqtt = &infrastructure.mqtt_client;
    let tasmota = client::TasmotaClient::new(mqtt, &settings.tasmota.event_topic);
    let z2m = client::Z2mClient::new(mqtt, &settings.z2m.event_topic);
    let lgtv = client::LgTvClient::new(mqtt, &settings.lgtv.base_topic);
    let ha = client::HomeAssistantClient::new(mqtt, &settings.homeassistant)?;

    let (thermostat_module, thermostat_reports, thermostat_device_ids) =
        acl::thermostat::ThermostatModule::new(z2m.clone()).await?;
    let thermostat_client = thermostat_module.client();

    let device_state_module = device_state::DeviceStateModule::new(
        &tasmota,
        &z2m,
        &lgtv,
        ha.clone(),
        energy_meter_bus.subscribe(),
        &settings.tado,
        settings.device_availability.clone(),
        infrastructure.sqlite_database.clone(),
        thermostat_reports,
        thermostat_device_ids,
    )
    .await?;
    device_state_module.initialize_availability()?;
    let energy_meter =
        frontends::energy_meter::EnergyMeter::new(infrastructure.sqlite_database.clone(), energy_meter_bus.emitter())?;
    if let Err(e) = energy_meter.publish_initial_readings() {
        tracing::error!("Error loading initial state for Energy Reading: {:?}", e);
    }

    let trigger_module = trigger::TriggerModule::new(infrastructure.sqlite_database.clone())?;
    let home_state_module = HomeStateModule::new(
        t!(25 hours),
        device_state_module.subscribe(),
        trigger_module.subscribe(),
        trigger_module.client(),
        device_state_module.client(),
    );

    let command_module = CommandModule::new(tasmota, z2m.clone(), lgtv, ha.clone(), &settings.nuki, thermostat_client);

    let automation_module =
        AutomationModule::new(home_state_module.subscribe(), command_module.client(), trigger_module.client());

    let homekit_module = settings
        .homebridge
        .new_runner(&infrastructure, trigger_module.client(), home_state_module.subscribe())
        .await;

    let remote_module = RemoteModule::new(&z2m, &ha, trigger_module.client()).await?;

    let observability_module = observability::ObservabilityModule::new(
        settings.metrics.victoria_url.clone(),
        device_state_module.subscribe(),
        home_state_module.subscribe(),
        device_state_module.client(),
    );

    let http_server_exec = async move {
        settings
            .http_server
            .run_server(move || vec![energy_meter.new_web_service()])
            .await
            .expect("HTTP server execution failed");
    };

    let thermostat_home_state_events = home_state_module.subscribe();
    let initial_home_state = home_state_module.bootstrap().await?;
    bootstrap_monitoring.finish()?;

    tracing::info!("Starting main loop");
    let tasks = vec![
        spawn_app_task("device-state", async move {
            device_state_module.run().await;
        }),
        spawn_app_task("automation", async move {
            automation_module.run().await;
        }),
        spawn_app_task("home-state", async move {
            home_state_module.run(initial_home_state).await;
        }),
        spawn_app_task("observability", async move {
            observability_module.run().await;
        }),
        spawn_app_task("http-server", async move {
            http_server_exec.await;
        }),
        spawn_app_task("thermostat", async move {
            thermostat_module.run(thermostat_home_state_events).await;
        }),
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
