mod config;

use crate::client::homeassistant::{HomeAssistantClient, StateChangedEvent, StateChanges, StateValue};
use crate::device_state::adapter::{IncomingData, IncomingDataSource};
use crate::device_state::{
    AllergenIndex, CompletionTime, DeviceAvailability, DeviceAvailabilityItem, FanActivity, IsRunning, LightLevel,
    ParticulateMatter, PowerAvailable, Presence, RelativeHumidity, Temperature,
};
use anyhow::bail;
use std::collections::HashMap;

use crate::core::time::{DateTime, Duration};
use serde_json::Value;

use crate::core::timeseries::DataPoint;
use crate::core::unit::{AllergenIndexValue, DegreeCelsius, FanSpeed, Lux, MicrogramsPerCubicMeter, Percent};
use crate::device_state::DeviceStateValue;

use crate::core::DeviceConfig;

const AVAILABILITY_SOURCE: &str = "HA";

#[derive(Debug, Default, Clone)]
struct ComfeeFanCache {
    powered: Option<bool>,
    fan_speed: Option<FanSpeed>,
}

#[derive(Debug, Clone)]
pub enum HaChannel {
    AllergenIndex(AllergenIndex),
    ParticulateMatter(ParticulateMatter),
    Temperature(Temperature),
    RelativeHumidity(RelativeHumidity),
    Powered(PowerAvailable),
    PresenceFromDeviceTracker(Presence),
    PresenceFromFP2(Presence),
    ComfeeDehumidifierFanPowerState(FanActivity),
    ComfeeDehumidifierFanSpeed(FanActivity),
    PhilipsAirPurifierFan(FanActivity),
    LightLevel(LightLevel),
    CompletionTime(CompletionTime),
    HomeConnectIsRunning(IsRunning),
}

pub struct HomeAssistantIncomingDataSource {
    client: HomeAssistantClient,
    listener: StateChanges,
    config: DeviceConfig<HaChannel>,
    initial_load: Option<Vec<StateChangedEvent>>,
    comfee_cache: HashMap<FanActivity, ComfeeFanCache>,
}

impl HomeAssistantIncomingDataSource {
    pub async fn new(client: HomeAssistantClient) -> anyhow::Result<Self> {
        let config = DeviceConfig::new(&config::default_ha_state_config());
        let listener = client.subscribe_state_changes().await?;
        Ok(Self {
            client,
            listener,
            config,
            initial_load: None,
            comfee_cache: HashMap::new(),
        })
    }
}

impl IncomingDataSource for HomeAssistantIncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        self.config
            .keys()
            .map(|item| DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, item))
            .collect()
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        loop {
            let msg = self.recv_state_changed_event().await?;
            let device_id = &msg.entity_id;

            let Some(channels) = self.config.get_optional(device_id) else {
                continue;
            };

            if channels.is_empty() {
                continue;
            }

            tracing::debug!("Received HomeAssistant event for devices {}: {:?}", device_id, channels);

            return Some(parse_configured_channels(device_id, channels, &msg, &mut self.comfee_cache));
        }
    }
}

impl HomeAssistantIncomingDataSource {
    async fn recv_state_changed_event(&mut self) -> Option<StateChangedEvent> {
        if self.initial_load.is_none() {
            self.initial_load = match self.client.get_current_state().await {
                Ok(v) => Some(v),
                Err(e) => {
                    tracing::error!("Error loading initial state for HA: {:?}", e);
                    Some(vec![])
                }
            };
        }

        match &mut self.initial_load {
            Some(data) if !data.is_empty() => data.pop(),
            _ => self.listener.recv().await,
        }
    }
}

fn parse_configured_channels(
    device_id: &str,
    channels: &[HaChannel],
    msg: &StateChangedEvent,
    comfee_cache: &mut HashMap<FanActivity, ComfeeFanCache>,
) -> Vec<IncomingData> {
    let mut incoming_data = vec![];

    for channel in channels {
        match &msg.state {
            StateValue::Available(state_value) => {
                tracing::info!("Received supported event {}", device_id);

                match parse_ha_channel(channel, state_value, &msg.attributes, msg.last_changed, comfee_cache) {
                    Ok(Some(dp)) => incoming_data.push(dp),
                    Ok(None) => {}
                    Err(e) => {
                        tracing::error!(
                            "Error processing homeassistant event of {} for channel {:?}: {:?}",
                            device_id,
                            channel,
                            e
                        );
                    }
                }
            }
            StateValue::Unavailable => {
                tracing::warn!("Value of {} is not available", device_id);
            }
        }

        incoming_data.push(to_item_availability(msg));
    }

    incoming_data
}

fn parse_ha_channel(
    channel: &HaChannel,
    ha_value: &str,
    attributes: &HashMap<String, serde_json::Value>,
    timestamp: DateTime,
    comfee_cache: &mut HashMap<FanActivity, ComfeeFanCache>,
) -> anyhow::Result<Option<IncomingData>> {
    let dp: Option<IncomingData> = match channel.clone() {
        HaChannel::AllergenIndex(channel) => Some(
            DataPoint::new(
                DeviceStateValue::AllergenIndex(channel, AllergenIndexValue(ha_value.parse()?)),
                timestamp,
            )
            .into(),
        ),
        HaChannel::ParticulateMatter(channel) => Some(
            DataPoint::new(
                DeviceStateValue::ParticulateMatter(channel, MicrogramsPerCubicMeter(ha_value.parse()?)),
                timestamp,
            )
            .into(),
        ),
        HaChannel::Temperature(channel) => Some(
            DataPoint::new(
                DeviceStateValue::Temperature(channel, DegreeCelsius(ha_value.parse()?)),
                timestamp,
            )
            .into(),
        ),
        HaChannel::RelativeHumidity(channel) => Some(
            DataPoint::new(
                DeviceStateValue::RelativeHumidity(channel, Percent(ha_value.parse()?)),
                timestamp,
            )
            .into(),
        ),
        HaChannel::CompletionTime(channel) => {
            let duration = parse_ha_duration(ha_value, attributes)?;
            Some(
                //TODO consider updating only when machine is running, but it requires keeping track
                //of running state internally
                DataPoint::new(DeviceStateValue::CompletionTime(channel, timestamp + duration), timestamp).into(),
            )
        }
        HaChannel::HomeConnectIsRunning(channel) => {
            Some(DataPoint::new(DeviceStateValue::IsRunning(channel, ha_value == "run"), timestamp).into())
        }
        HaChannel::Powered(channel) => {
            Some(DataPoint::new(DeviceStateValue::PowerAvailable(channel, ha_value == "on"), timestamp).into())
        }
        HaChannel::PresenceFromDeviceTracker(channel) => {
            Some(DataPoint::new(DeviceStateValue::Presence(channel, ha_value == "home"), timestamp).into())
        }
        HaChannel::LightLevel(channel) => {
            Some(DataPoint::new(DeviceStateValue::LightLevel(channel, Lux(ha_value.parse()?)), timestamp).into())
        }
        HaChannel::PresenceFromFP2(channel) => {
            Some(DataPoint::new(DeviceStateValue::Presence(channel, ha_value == "on"), timestamp).into())
        }
        HaChannel::ComfeeDehumidifierFanSpeed(channel) => {
            let preset_mode = attributes.get("preset_mode").and_then(|v| v.as_str());
            let fan_speed = match preset_mode {
                Some("Low") => FanSpeed::Low,
                Some("Medium") => FanSpeed::Medium,
                Some("High") => FanSpeed::High,
                _ => bail!("Unknown fan speed value: {:?}", preset_mode),
            };

            update_comfee_state(comfee_cache, channel, ComfeeFanUpdate::FanSpeed(fan_speed), timestamp)
        }
        HaChannel::ComfeeDehumidifierFanPowerState(channel) => {
            let on = ha_value == "on";

            update_comfee_state(comfee_cache, channel, ComfeeFanUpdate::Powered(on), timestamp)
        }
        HaChannel::PhilipsAirPurifierFan(channel) => Some(
            DataPoint::new(
                DeviceStateValue::FanActivity(
                    channel,
                    philips_air_purifier_speed(ha_value, attributes.get("preset_mode").and_then(|v| v.as_str()))?,
                ),
                timestamp,
            )
            .into(),
        ),
    };

    Ok(dp)
}

fn parse_ha_duration(ha_value: &str, attributes: &HashMap<String, Value>) -> anyhow::Result<Duration> {
    let remaining: f64 = ha_value.parse()?;
    let duration = match attributes.get("unit_of_measurement").and_then(|v| v.as_str()) {
        Some("h") => Duration::millis((remaining * 60.0 * 60.0 * 1000.0).round() as i64),
        Some("min") => Duration::millis((remaining * 60.0 * 1000.0).round() as i64),
        Some("s") => Duration::millis((remaining * 1000.0).round() as i64),
        Some("ms") => Duration::millis(remaining.round() as i64),
        None => {
            bail!("Attribute unit_of_measurement missing from payload")
        }
        Some(unit) => {
            bail!("Unknown unit_of_measurement attribute value: {:?}", unit)
        }
    };

    Ok(duration)
}

fn philips_air_purifier_speed(ha_value: &str, preset_mode: Option<&str>) -> anyhow::Result<FanSpeed> {
    if ha_value == "off" {
        return Ok(FanSpeed::Off);
    }

    let fan_speed = match preset_mode {
        Some("auto" | "allergen" | "bacteria" | "sleep" | "speed_1") => FanSpeed::Low,
        Some("speed_2") => FanSpeed::Medium,
        Some("speed_3" | "turbo") => FanSpeed::High,
        _ => bail!("Unknown living room air purifier fan speed value: {:?}", preset_mode),
    };

    Ok(fan_speed)
}

#[derive(Debug, Clone)]
enum ComfeeFanUpdate {
    FanSpeed(FanSpeed),
    Powered(bool),
}

fn update_comfee_state(
    comfee_cache: &mut HashMap<FanActivity, ComfeeFanCache>,
    channel: FanActivity,
    update: ComfeeFanUpdate,
    timestamp: DateTime,
) -> Option<IncomingData> {
    tracing::info!(
        "Trying to update Comfee state for channel {:?} with update {:?}",
        channel,
        update
    );

    let state = comfee_cache.entry(channel).or_default();

    tracing::info!("Current Comfee state for channel {:?} is {:?}", channel, state);

    match update {
        ComfeeFanUpdate::FanSpeed(fan_speed) => state.fan_speed = Some(fan_speed),
        ComfeeFanUpdate::Powered(on) => state.powered = Some(on),
    }

    match (state.powered, state.fan_speed) {
        (Some(false), Some(_)) => {
            tracing::info!("Comfee fan is powered off, setting speed to Off");
            Some(DataPoint::new(DeviceStateValue::FanActivity(channel, FanSpeed::Off), timestamp).into())
        }
        (Some(true), Some(fan_speed)) => {
            tracing::info!("Comfee fan is powered on, setting speed to {:?}", fan_speed);
            Some(DataPoint::new(DeviceStateValue::FanActivity(channel, fan_speed), timestamp).into())
        }
        _ => None,
    }
}

fn to_item_availability(new_state: &StateChangedEvent) -> IncomingData {
    let entity_id: &str = &new_state.entity_id;

    DeviceAvailability {
        item: DeviceAvailabilityItem::new(AVAILABILITY_SOURCE, entity_id),
        last_seen: new_state.last_updated,
        marked_offline: matches!(new_state.state, StateValue::Unavailable),
    }
    .into()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::core::unit::AllergenIndexValue;
    use crate::t;
    use serde_json::json;

    fn extract_state_value(value: IncomingData) -> DeviceStateValue {
        match value {
            IncomingData::StateValue(dp) => dp.value,
            IncomingData::ItemAvailability(_) => panic!("Expected state value"),
        }
    }

    fn state_event(entity_id: &str, state: StateValue) -> StateChangedEvent {
        StateChangedEvent {
            entity_id: entity_id.to_string(),
            state,
            last_changed: t!(now),
            last_updated: t!(now),
            attributes: HashMap::new(),
        }
    }

    fn state_values(items: &[IncomingData]) -> Vec<DeviceStateValue> {
        items
            .iter()
            .filter_map(|item| match item {
                IncomingData::StateValue(dp) => Some(dp.value.clone()),
                IncomingData::ItemAvailability(_) => None,
            })
            .collect()
    }

    fn availabilities(items: &[IncomingData]) -> Vec<&DeviceAvailability> {
        items
            .iter()
            .filter_map(|item| match item {
                IncomingData::StateValue(_) => None,
                IncomingData::ItemAvailability(availability) => Some(availability),
            })
            .collect()
    }

    #[test]
    fn comfee_combines_power_and_speed_reports_and_remembers_speed_when_off() -> anyhow::Result<()> {
        let mut cache = HashMap::new();
        let fan = FanActivity::BedroomDehumidifier;
        let speed = HaChannel::ComfeeDehumidifierFanSpeed(fan);
        let power = HaChannel::ComfeeDehumidifierFanPowerState(fan);
        let attributes = HashMap::from([("preset_mode".into(), json!("Medium"))]);
        assert!(parse_ha_channel(&speed, "on", &attributes, t!(now), &mut cache)?.is_none());
        for (value, expected) in [("off", FanSpeed::Off), ("on", FanSpeed::Medium)] {
            let update = parse_ha_channel(&power, value, &HashMap::new(), t!(now), &mut cache)?.unwrap();
            assert_eq!(extract_state_value(update), DeviceStateValue::FanActivity(fan, expected));
        }
        Ok(())
    }

    #[test]
    fn parses_allergen_index() {
        let value = parse_ha_channel(
            &HaChannel::AllergenIndex(AllergenIndex::LivingRoom),
            "7",
            &HashMap::new(),
            t!(now),
            &mut HashMap::new(),
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            extract_state_value(value),
            DeviceStateValue::AllergenIndex(AllergenIndex::LivingRoom, AllergenIndexValue(7),)
        );
    }

    #[test]
    fn parses_pm25() {
        let value = parse_ha_channel(
            &HaChannel::ParticulateMatter(ParticulateMatter::LivingRoomPM25),
            "3.25",
            &HashMap::new(),
            t!(now),
            &mut HashMap::new(),
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            extract_state_value(value),
            DeviceStateValue::ParticulateMatter(ParticulateMatter::LivingRoomPM25, MicrogramsPerCubicMeter(3.25),)
        );
    }

    #[test]
    fn parses_estimated_completion_time_from_remaining_minutes() {
        let now = DateTime::from_static_iso("2025-01-01T12:00:00Z");

        let value = parse_ha_channel(
            &HaChannel::CompletionTime(CompletionTime::WashingMachineEstimated),
            "140.0",
            &HashMap::from([("unit_of_measurement".to_string(), json!("min"))]),
            now,
            &mut HashMap::new(),
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            extract_state_value(value),
            DeviceStateValue::CompletionTime(CompletionTime::WashingMachineEstimated, now + Duration::minutes(140))
        );
    }

    #[test]
    fn washer_is_running_only_during_run_operation_state() {
        for (state, expected) in [
            ("run", true),
            ("ready", false),
            ("pause", false),
            ("delayedstart", false),
        ] {
            let value = parse_ha_channel(
                &HaChannel::HomeConnectIsRunning(IsRunning::WashingMachine),
                state,
                &HashMap::new(),
                t!(now),
                &mut HashMap::new(),
            )
            .unwrap()
            .unwrap();

            assert_eq!(
                extract_state_value(value),
                DeviceStateValue::IsRunning(IsRunning::WashingMachine, expected)
            );
        }
    }

    #[test]
    fn bedroom_dehumidifier_reports_appliance_climate_separately() {
        let config = DeviceConfig::new(&config::default_ha_state_config());
        for (entity, value, expected) in [
            (
                "sensor.dehumidifier_34e8_temperature",
                "16.0",
                DeviceStateValue::Temperature(Temperature::BedroomDehumidifier, DegreeCelsius(16.0)),
            ),
            (
                "sensor.dehumidifier_34e8_humidity",
                "72",
                DeviceStateValue::RelativeHumidity(RelativeHumidity::BedroomDehumidifier, Percent(72.0)),
            ),
        ] {
            let channels = config.get_optional(entity).unwrap();
            let mut event = state_event(entity, StateValue::Available(value.into()));
            event.last_changed = event.last_updated - t!(5 minutes);
            let items = parse_configured_channels(entity, channels, &event, &mut HashMap::new());
            assert_eq!(state_values(&items), vec![expected]);
            assert!(
                items
                    .iter()
                    .any(|item| matches!(item, IncomingData::StateValue(dp) if dp.timestamp == event.last_changed))
            );
            assert_eq!(availabilities(&items)[0].last_seen, event.last_updated);
        }
    }

    #[test]
    fn unavailable_configured_state_emits_availability_only() {
        let event = state_event("sensor.test", StateValue::Unavailable);

        let items = parse_configured_channels(
            "sensor.test",
            &[HaChannel::Powered(PowerAvailable::LivingRoomNotificationLight)],
            &event,
            &mut HashMap::new(),
        );

        assert!(state_values(&items).is_empty());

        let availabilities = availabilities(&items);
        assert_eq!(availabilities.len(), 1);
        assert_eq!(availabilities[0].item.source, AVAILABILITY_SOURCE);
        assert_eq!(availabilities[0].item.item, "sensor.test");
        assert!(availabilities[0].marked_offline);
    }

    #[test]
    fn parse_error_does_not_block_other_configured_channels() {
        let event = state_event("sensor.test", StateValue::Available("on".to_string()));

        let items = parse_configured_channels(
            "sensor.test",
            &[
                HaChannel::AllergenIndex(AllergenIndex::LivingRoom),
                HaChannel::Powered(PowerAvailable::LivingRoomNotificationLight),
            ],
            &event,
            &mut HashMap::new(),
        );

        assert_eq!(
            state_values(&items),
            vec![DeviceStateValue::PowerAvailable(
                PowerAvailable::LivingRoomNotificationLight,
                true
            )]
        );

        let availabilities = availabilities(&items);
        assert_eq!(availabilities.len(), 2);
        assert!(availabilities.iter().all(|availability| !availability.marked_offline));
    }

    #[test]
    fn maps_philips_air_purifier_presets() {
        assert_eq!(philips_air_purifier_speed("on", Some("auto")).unwrap(), FanSpeed::Low);
        assert_eq!(philips_air_purifier_speed("on", Some("allergen")).unwrap(), FanSpeed::Low);
        assert_eq!(philips_air_purifier_speed("on", Some("bacteria")).unwrap(), FanSpeed::Low);
        assert_eq!(philips_air_purifier_speed("on", Some("sleep")).unwrap(), FanSpeed::Low);
        assert_eq!(philips_air_purifier_speed("on", Some("speed_1")).unwrap(), FanSpeed::Low);
        assert_eq!(philips_air_purifier_speed("on", Some("speed_2")).unwrap(), FanSpeed::Medium);
        assert_eq!(philips_air_purifier_speed("on", Some("speed_3")).unwrap(), FanSpeed::High);
        assert_eq!(philips_air_purifier_speed("on", Some("turbo")).unwrap(), FanSpeed::High);
    }

    #[test]
    fn maps_philips_air_purifier_off_without_preset() {
        assert_eq!(philips_air_purifier_speed("off", None).unwrap(), FanSpeed::Off);
    }

    #[test]
    fn rejects_unknown_philips_air_purifier_preset() {
        assert!(philips_air_purifier_speed("on", Some("unknown")).is_err());
    }

    #[test]
    fn parses_philips_air_purifier_fan_state() {
        let attributes = HashMap::from([("preset_mode".to_string(), json!("turbo"))]);

        let value = parse_ha_channel(
            &HaChannel::PhilipsAirPurifierFan(FanActivity::LivingRoomAirPurifier),
            "on",
            &attributes,
            t!(now),
            &mut HashMap::new(),
        )
        .unwrap()
        .unwrap();

        assert_eq!(
            extract_state_value(value),
            DeviceStateValue::FanActivity(FanActivity::LivingRoomAirPurifier, FanSpeed::High,)
        );
    }
}
