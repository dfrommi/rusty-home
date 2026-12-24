use crate::{
    core::{domain::Radiator, time::DateTime, unit::*},
    device_state::{DeviceStateValue as V, domain::*},
};

use super::{decode, encode};

fn samples() -> Vec<V> {
    let r = Radiator::Bedroom;
    vec![
        V::AllergenIndex(AllergenIndex::LivingRoom, AllergenIndexValue(3)),
        V::CompletionTime(
            CompletionTime::WashingMachineEstimated,
            DateTime::from_static_iso("2026-03-10T12:00:00.123Z"),
        ),
        V::EnergySaving(EnergySaving::LivingRoomTv, true),
        V::CurrentPowerUsage(CurrentPowerUsage::Fridge, Watt(23.7)),
        V::FanActivity(FanActivity::LivingRoomAirPurifier, FanSpeed::Medium),
        V::EffectiveValveOpening(EffectiveValveOpening::Radiator(r), Percent(45.0)),
        V::ValveOpeningLimit(ValveOpeningLimit::Radiator(r), Percent(80.0)),
        V::ThermostatHeating(ThermostatHeating::Radiator(r), false),
        V::ThermostatInHeatMode(ThermostatInHeatMode::Radiator(r), true),
        V::IsRunning(IsRunning::WashingMachine, true),
        V::LightLevel(LightLevel::Kitchen, Lux(123)),
        V::Opened(Opened::KitchenWindow, false),
        V::ParticulateMatter(ParticulateMatter::LivingRoomPM25, MicrogramsPerCubicMeter(3.2)),
        V::PowerAvailable(PowerAvailable::Dehumidifier, true),
        V::Presence(Presence::AtHomeDennis, false),
        V::RelativeHumidity(RelativeHumidity::Outside, Percent(51.5)),
        V::HeatingSetPoint(HeatingSetPoint::Lower(r), DegreeCelsius(19.5)),
        V::Temperature(Temperature::Outside, DegreeCelsius(-2.1)),
        V::TotalEnergyConsumption(TotalEnergyConsumption::Fridge, KiloWattHours(123.456)),
        V::TotalRadiatorConsumption(TotalRadiatorConsumption::LivingRoomBig, HeatingUnit(1234.0)),
    ]
}

#[test]
fn device_payloads_round_trip() -> anyhow::Result<()> {
    for value in samples() {
        let id = DeviceStateId::from(&value);
        let json = encode(id, &value)?;
        assert_eq!(decode(id, &json)?, value);
        match value {
            V::FanActivity(..) => assert_eq!(json, r#""medium""#),
            V::Presence(..) => assert_eq!(json, "false"),
            V::LightLevel(..) => assert_eq!(json, "123"),
            V::Temperature(..) => assert_eq!(json, "-2.1"),
            V::CompletionTime(..) => assert_eq!(decode(id, r#""2026-03-10T12:00:00.123Z""#)?, value),
            _ => {}
        }
    }
    Ok(())
}

#[test]
fn device_payloads_preserve_precision() -> anyhow::Result<()> {
    for value in [
        V::LightLevel(LightLevel::Kitchen, Lux(i64::MAX)),
        V::CompletionTime(
            CompletionTime::WashingMachineEstimated,
            DateTime::from_static_iso("2026-03-10T12:00:00.123456Z"),
        ),
        V::CurrentPowerUsage(CurrentPowerUsage::Fridge, Watt(0.1 + 0.2)),
    ] {
        assert_eq!(decode(DeviceStateId::from(&value), &serde_json::to_string(&value)?)?, value);
    }
    Ok(())
}

#[test]
fn device_payload_validation_rejects_invalid_values() -> anyhow::Result<()> {
    let id = DeviceStateId::Presence(Presence::AtHomeDennis);
    for json in ["1", "null", "true false"] {
        assert!(decode(id, json).is_err());
    }
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let value = V::CurrentPowerUsage(CurrentPowerUsage::Fridge, Watt(number));
        // serde_json encodes non-finite floats as null. Validate before persisting.
        assert!(encode(DeviceStateId::from(&value), &value).is_err());
    }
    Ok(())
}
