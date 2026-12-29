use std::ops::RangeInclusive;

use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, Host, SupportedBufferSize, SupportedStreamConfigRange};

use crate::DeviceError;

const COMMON_RATES: [u32; 10] = [
    8_000, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000,
];

/// A device and what it can do.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceInfo {
    /// Stays the same when the computer restarts.
    pub id: String,
    pub name: String,
    pub channels: u16,
    pub sample_rates: Vec<u32>,
    pub default_sample_rate: Option<u32>,
    pub buffer_frames: Option<RangeInclusive<u32>>,
    pub is_default: bool,
}

/// The audio systems of this computer. The first is the usual one.
pub fn systems() -> Vec<String> {
    let usual = cpal::default_host().id();
    let mut hosts = atome::output::list_hosts();
    hosts.sort_by_key(|host| host.id() != usual);
    hosts
        .iter()
        .map(|host| host.id().name().to_owned())
        .collect()
}

pub(crate) fn host(system: Option<&str>) -> Result<Host, DeviceError> {
    let Some(name) = system else {
        return Ok(cpal::default_host());
    };
    atome::output::list_hosts()
        .into_iter()
        .find(|host| host.id().name() == name)
        .ok_or_else(|| DeviceError::System(name.to_owned()))
}

pub(crate) fn id_of(device: &Device) -> Option<String> {
    device.id().ok().map(|id| id.to_string())
}

pub(crate) fn name_of(device: &Device) -> String {
    device
        .description()
        .map_or_else(|_| device.to_string(), |about| about.name().to_owned())
}

/// The devices that `system` can play to.
pub fn outputs(system: Option<&str>) -> Result<Vec<DeviceInfo>, DeviceError> {
    let host = host(system)?;
    let default = host
        .default_output_device()
        .and_then(|device| id_of(&device));
    let devices = atome::output::list_devices(Some(host))?;
    Ok(describe(devices, default, |device| {
        let ranges = device.supported_output_configs().ok()?.collect();
        let rate = device.default_output_config().ok();
        Some((ranges, rate.map(|config| config.sample_rate())))
    }))
}

/// The devices that `system` can record from.
pub fn inputs(system: Option<&str>) -> Result<Vec<DeviceInfo>, DeviceError> {
    let host = host(system)?;
    let default = host
        .default_input_device()
        .and_then(|device| id_of(&device));
    let devices = atome::input::list_devices(Some(host))?;
    Ok(describe(devices, default, |device| {
        let ranges = device.supported_input_configs().ok()?.collect();
        let rate = device.default_input_config().ok();
        Some((ranges, rate.map(|config| config.sample_rate())))
    }))
}

type Abilities = (Vec<SupportedStreamConfigRange>, Option<u32>);

fn describe(
    devices: Vec<Device>,
    default: Option<String>,
    abilities: impl Fn(&Device) -> Option<Abilities>,
) -> Vec<DeviceInfo> {
    let describe = |device: Device| {
        let id = id_of(&device)?;
        let (ranges, default_sample_rate) = abilities(&device)?;
        let mut sample_rates: Vec<u32> = COMMON_RATES
            .into_iter()
            .chain(default_sample_rate)
            .filter(|rate| ranges.iter().any(|range| range.contains_rate(*rate)))
            .collect();
        sample_rates.sort_unstable();
        sample_rates.dedup();
        let sizes = ranges.iter().filter_map(|range| match range.buffer_size() {
            SupportedBufferSize::Range { min, max } => Some((*min, *max)),
            SupportedBufferSize::Unknown => None,
        });
        let sizes = sizes.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        Some(DeviceInfo {
            name: name_of(&device),
            channels: ranges.iter().map(|range| range.channels()).max()?,
            sample_rates,
            default_sample_rate,
            buffer_frames: sizes.map(|(least, most)| least..=most),
            is_default: Some(&id) == default.as_ref(),
            id,
        })
    };
    devices.into_iter().filter_map(describe).collect()
}
