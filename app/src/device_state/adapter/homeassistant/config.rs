use crate::device_state::{
    AllergenIndex, CompletionTime, FanActivity, IsRunning, LightLevel, ParticulateMatter, PowerAvailable, Presence,
    RelativeHumidity, Temperature,
};

use super::HaChannel;

pub fn default_ha_state_config() -> Vec<(&'static str, HaChannel)> {
    vec![
        //
        // APPLIANCE PROGRESS
        //
        (
            "sensor.bosch_washer_remaining_program_time",
            HaChannel::CompletionTime(CompletionTime::WashingMachineEstimated),
        ),
        (
            "sensor.bosch_washer_operation_state",
            HaChannel::HomeConnectIsRunning(IsRunning::WashingMachine),
        ),
        //
        // AIR QUALITY
        //
        (
            "sensor.wohnzimmer_indoor_allergen_index",
            HaChannel::AllergenIndex(AllergenIndex::LivingRoom),
        ),
        (
            "sensor.zhimi_de_974125313_rmb1_pm2_5_density_p_3_4",
            HaChannel::ParticulateMatter(ParticulateMatter::BedroomAirPurifierPM25),
        ),
        (
            "sensor.wohnzimmer_pm2_5",
            HaChannel::ParticulateMatter(ParticulateMatter::LivingRoomPM25),
        ),
        //
        // TEMPERATURE
        //
        (
            "sensor.zhimi_de_974125313_rmb1_temperature_p_3_7",
            HaChannel::Temperature(Temperature::BedroomAirPurifier),
        ),
        (
            "sensor.dehumidifier_34e8_temperature",
            HaChannel::Temperature(Temperature::BedroomDehumidifier),
        ),
        ("sensor.home_temperature", HaChannel::Temperature(Temperature::Outside)),
        //
        // HUMIDITY
        //
        (
            "sensor.zhimi_de_974125313_rmb1_relative_humidity_p_3_1",
            HaChannel::RelativeHumidity(RelativeHumidity::BedroomAirPurifier),
        ),
        (
            "sensor.dehumidifier_34e8_humidity",
            HaChannel::RelativeHumidity(RelativeHumidity::BedroomDehumidifier),
        ),
        (
            "sensor.home_relative_humidity",
            HaChannel::RelativeHumidity(RelativeHumidity::Outside),
        ),
        //
        // POWERED STATE
        //
        (
            "switch.zhimi_de_974125313_rmb1_on_p_2_1",
            HaChannel::Powered(PowerAvailable::BedroomAirPurifier),
        ),
        (
            // At switch-off the washer disconnects, but its power sensor goes unavailable instead of reporting off.
            "binary_sensor.bosch_washer_connection",
            HaChannel::Powered(PowerAvailable::WashingMachine),
        ),
        ("light.hue_go", HaChannel::Powered(PowerAvailable::LivingRoomNotificationLight)),
        //
        // PRESENCE
        //
        (
            "device_tracker.jarvis",
            HaChannel::PresenceFromDeviceTracker(Presence::AtHomeDennis),
        ),
        (
            "device_tracker.simi_2",
            HaChannel::PresenceFromDeviceTracker(Presence::AtHomeSabine),
        ),
        (
            "binary_sensor.presence_sensor_fp2_2222_presence_sensor_1",
            HaChannel::PresenceFromFP2(Presence::LivingRoomArea),
        ),
        (
            "binary_sensor.presence_sensor_fp2_2222_presence_sensor_2",
            HaChannel::PresenceFromFP2(Presence::LivingRoomCouch),
        ),
        (
            "binary_sensor.presence_sensor_fp2_d775_presence_sensor_1",
            HaChannel::PresenceFromFP2(Presence::KitchenArea),
        ),
        (
            "binary_sensor.presence_sensor_fp2_2ed8_presence_sensor_3",
            HaChannel::PresenceFromFP2(Presence::RoomOfRequirementsDesk),
        ),
        //
        // FAN SPEED
        //
        (
            "fan.dehumidifier_34e8_fan",
            HaChannel::ComfeeDehumidifierFanSpeed(FanActivity::BedroomDehumidifier),
        ),
        (
            "humidifier.dehumidifier_34e8",
            HaChannel::ComfeeDehumidifierFanPowerState(FanActivity::BedroomDehumidifier),
        ),
        (
            "fan.wohnzimmer",
            HaChannel::PhilipsAirPurifierFan(FanActivity::LivingRoomAirPurifier),
        ),
        //
        // LIGHT LEVEL
        //
        (
            "sensor.presence_sensor_fp2_2222_light_sensor_light_level",
            HaChannel::LightLevel(LightLevel::LivingRoom),
        ),
        (
            "sensor.presence_sensor_fp2_d775_light_sensor_light_level",
            HaChannel::LightLevel(LightLevel::Kitchen),
        ),
        (
            "sensor.presence_sensor_fp2_2b4e_light_sensor_light_level",
            HaChannel::LightLevel(LightLevel::Bedroom),
        ),
        (
            "sensor.presence_sensor_fp2_2ed8_light_sensor_light_level",
            HaChannel::LightLevel(LightLevel::RoomOfRequirements),
        ),
    ]
}
