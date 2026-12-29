use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectSetPropertyData, kAudioDevicePropertyMute, kAudioDevicePropertyScopeOutput,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
};

/// The volume of the whole device: `kAudioHardwareServiceDeviceProperty_VirtualMainVolume`.
const MAIN_VOLUME: u32 = u32::from_be_bytes(*b"vmvc");

fn address(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// `T` must be the type of the property.
fn read<T: Copy + Default>(
    object: AudioObjectID,
    address: AudioObjectPropertyAddress,
) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    // SAFETY: every pointer is valid for the call, and `size` is the space in `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0).then_some(value)
}

/// `T` must be the type of the property.
fn write<T: Copy>(value: T, address: AudioObjectPropertyAddress) -> Option<()> {
    let mut value = value;
    // SAFETY: every pointer is valid for the call, and the size is that of `value`.
    let status = unsafe {
        AudioObjectSetPropertyData(
            device()?,
            NonNull::from(&address),
            0,
            std::ptr::null(),
            size_of::<T>() as u32,
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0).then_some(())
}

fn device() -> Option<AudioObjectID> {
    let default = address(
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
    );
    read(kAudioObjectSystemObject as AudioObjectID, default).filter(|device| *device != 0)
}

pub(super) fn get() -> Option<f32> {
    read(
        device()?,
        address(MAIN_VOLUME, kAudioDevicePropertyScopeOutput),
    )
}

pub(super) fn set(level: f32) -> Option<()> {
    write(level, address(MAIN_VOLUME, kAudioDevicePropertyScopeOutput))
}

pub(super) fn is_muted() -> Option<bool> {
    let mute = address(kAudioDevicePropertyMute, kAudioDevicePropertyScopeOutput);
    read::<u32>(device()?, mute).map(|muted| muted != 0)
}

pub(super) fn set_muted(is_muted: bool) -> Option<()> {
    let mute = address(kAudioDevicePropertyMute, kAudioDevicePropertyScopeOutput);
    write(u32::from(is_muted), mute)
}
