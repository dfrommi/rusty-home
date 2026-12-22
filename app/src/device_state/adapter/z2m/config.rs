use super::Z2mChannel;
use crate::core::domain::Radiator;
use crate::core::unit::KiloWattHours;
use crate::device_state::*;

pub fn default_z2m_state_config() -> Vec<(&'static str, Z2mChannel)> {
    vec![
        //
        // CLIMATE SENSORS
        //
        (
            "living_room/temp_sensor_radiator_small",
            Z2mChannel::ClimateSensor(
                Temperature::Radiator(Radiator::LivingRoomSmall),
                RelativeHumidity::Radiator(Radiator::LivingRoomSmall),
            ),
        ),
        (
            "living_room/temp_sensor_radiator_small_pipe",
            Z2mChannel::ClimateSensor(
                Temperature::RadiatorPipe(Radiator::LivingRoomSmall),
                RelativeHumidity::RadiatorPipe(Radiator::LivingRoomSmall),
            ),
        ),
        (
            "living_room/temp_sensor_radiator_big",
            Z2mChannel::ClimateSensor(
                Temperature::Radiator(Radiator::LivingRoomBig),
                RelativeHumidity::Radiator(Radiator::LivingRoomBig),
            ),
        ),
        (
            "living_room/temp_sensor_radiator_big_pipe",
            Z2mChannel::ClimateSensor(
                Temperature::RadiatorPipe(Radiator::LivingRoomBig),
                RelativeHumidity::RadiatorPipe(Radiator::LivingRoomBig),
            ),
        ),
        (
            "bedroom/temp_sensor_bed",
            Z2mChannel::ClimateSensor(Temperature::Bedroom, RelativeHumidity::Bedroom),
        ),
        (
            "bedroom/temp_sensor_radiator",
            Z2mChannel::ClimateSensor(
                Temperature::Radiator(Radiator::Bedroom),
                RelativeHumidity::Radiator(Radiator::Bedroom),
            ),
        ),
        (
            "bedroom/temp_sensor_radiator_pipe",
            Z2mChannel::ClimateSensor(
                Temperature::RadiatorPipe(Radiator::Bedroom),
                RelativeHumidity::RadiatorPipe(Radiator::Bedroom),
            ),
        ),
        (
            "bedroom/temp_sensor_outer_wall",
            Z2mChannel::ClimateSensor(Temperature::BedroomOuterWall, RelativeHumidity::BedroomOuterWall),
        ),
        (
            "room_of_requirements/temp_sensor_radiator",
            Z2mChannel::ClimateSensor(
                Temperature::Radiator(Radiator::RoomOfRequirements),
                RelativeHumidity::Radiator(Radiator::RoomOfRequirements),
            ),
        ),
        (
            "room_of_requirements/temp_sensor_radiator_pipe",
            Z2mChannel::ClimateSensor(
                Temperature::RadiatorPipe(Radiator::RoomOfRequirements),
                RelativeHumidity::RadiatorPipe(Radiator::RoomOfRequirements),
            ),
        ),
        (
            "bathroom/temp_sensor",
            Z2mChannel::ClimateSensor(Temperature::BathroomShower, RelativeHumidity::BathroomShower),
        ),
        (
            "bathroom/dehumidifier",
            Z2mChannel::ClimateSensor(Temperature::Dehumidifier, RelativeHumidity::Dehumidifier),
        ),
        (
            "bathroom/temp_sensor_radiator",
            Z2mChannel::ClimateSensor(
                Temperature::Radiator(Radiator::Bathroom),
                RelativeHumidity::Radiator(Radiator::Bathroom),
            ),
        ),
        (
            "bathroom/temp_sensor_radiator_pipe",
            Z2mChannel::ClimateSensor(
                Temperature::RadiatorPipe(Radiator::Bathroom),
                RelativeHumidity::RadiatorPipe(Radiator::Bathroom),
            ),
        ),
        (
            "kitchen/temp_sensor",
            Z2mChannel::ClimateSensor(Temperature::Kitchen, RelativeHumidity::Kitchen),
        ),
        (
            "kitchen/temp_sensor_radiator",
            Z2mChannel::ClimateSensor(
                Temperature::Radiator(Radiator::Kitchen),
                RelativeHumidity::Radiator(Radiator::Kitchen),
            ),
        ),
        (
            "kitchen/temp_sensor_radiator_pipe",
            Z2mChannel::ClimateSensor(
                Temperature::RadiatorPipe(Radiator::Kitchen),
                RelativeHumidity::RadiatorPipe(Radiator::Kitchen),
            ),
        ),
        //
        // WINDOW CONTACTS
        //
        ("bedroom/window", Z2mChannel::ContactSensor(Opened::BedroomWindow)),
        (
            "living_room/balcony_door",
            Z2mChannel::ContactSensor(Opened::LivingRoomBalconyDoor),
        ),
        (
            "living_room/window_left",
            Z2mChannel::ContactSensor(Opened::LivingRoomWindowLeft),
        ),
        (
            "living_room/window_right",
            Z2mChannel::ContactSensor(Opened::LivingRoomWindowRight),
        ),
        (
            "living_room/window_side",
            Z2mChannel::ContactSensor(Opened::LivingRoomWindowSide),
        ),
        ("kitchen/window", Z2mChannel::ContactSensor(Opened::KitchenWindow)),
        (
            "room_of_requirements/window_left",
            Z2mChannel::ContactSensor(Opened::RoomOfRequirementsWindowLeft),
        ),
        (
            "room_of_requirements/window_right",
            Z2mChannel::ContactSensor(Opened::RoomOfRequirementsWindowRight),
        ),
        (
            "room_of_requirements/window_side",
            Z2mChannel::ContactSensor(Opened::RoomOfRequirementsWindowSide),
        ),
        //
        // POWER PLUGS
        //
        (
            "kitchen/multiplug",
            Z2mChannel::PowerPlug(
                CurrentPowerUsage::KitchenMultiPlug,
                TotalEnergyConsumption::KitchenMultiPlug,
                KiloWattHours(0.0),
                None,
            ),
        ),
        (
            "living_room/couch_plug",
            Z2mChannel::PowerPlug(
                CurrentPowerUsage::CouchPlug,
                TotalEnergyConsumption::CouchPlug,
                KiloWattHours(0.0),
                None,
            ),
        ),
        (
            "room_of_requirements/makerspace",
            Z2mChannel::PowerPlug(
                CurrentPowerUsage::RoomOfRequirementsDesk,
                TotalEnergyConsumption::RoomOfRequirementsDesk,
                KiloWattHours(0.0),
                None,
            ),
        ),
        (
            "room_of_requirements/desk_monitor",
            Z2mChannel::PowerPlug(
                CurrentPowerUsage::RoomOfRequirementsMonitor,
                TotalEnergyConsumption::RoomOfRequirementsMonitor,
                KiloWattHours(0.0),
                None,
            ),
        ),
        (
            "bathroom/dehumidifier_plug",
            Z2mChannel::PowerPlug(
                CurrentPowerUsage::Dehumidifier,
                TotalEnergyConsumption::Dehumidifier,
                KiloWattHours(127.294),
                Some(PowerAvailable::Dehumidifier),
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radiator_pipe_sensors_map_temperature_and_humidity_for_every_radiator() {
        let config = default_z2m_state_config();
        let pipe_sensors = [
            ("living_room/temp_sensor_radiator_big_pipe", Radiator::LivingRoomBig),
            ("living_room/temp_sensor_radiator_small_pipe", Radiator::LivingRoomSmall),
            ("bedroom/temp_sensor_radiator_pipe", Radiator::Bedroom),
            ("kitchen/temp_sensor_radiator_pipe", Radiator::Kitchen),
            ("room_of_requirements/temp_sensor_radiator_pipe", Radiator::RoomOfRequirements),
            ("bathroom/temp_sensor_radiator_pipe", Radiator::Bathroom),
        ];

        for (device_id, radiator) in pipe_sensors {
            let Some((
                _,
                Z2mChannel::ClimateSensor(
                    Temperature::RadiatorPipe(temperature),
                    RelativeHumidity::RadiatorPipe(humidity),
                ),
            )) = config.iter().find(|(configured_id, _)| configured_id == &device_id)
            else {
                panic!("missing temperature and humidity mapping for {device_id}");
            };

            assert_eq!(*temperature, radiator);
            assert_eq!(*humidity, radiator);
        }
    }
}
