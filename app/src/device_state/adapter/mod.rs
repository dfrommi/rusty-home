pub mod db;
pub mod energy_meter;
pub mod homeassistant;
pub mod hue;
pub mod lgtv;
pub mod tado;
pub mod tasmota;
pub mod thermostat;
pub mod z2m;

use crate::{
    core::timeseries::DataPoint,
    device_state::{DeviceAvailability, DeviceAvailabilityItem, DeviceStateValue},
};

#[derive(Debug, Clone, derive_more::From)]
pub enum IncomingData {
    StateValue(DataPoint<DeviceStateValue>),
    ItemAvailability(DeviceAvailability),
}

pub trait IncomingDataSource {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem>;

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>>;
}
