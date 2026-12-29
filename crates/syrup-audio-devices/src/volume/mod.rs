//! The volume of the system's default output device.
//!
//! Every function returns `None` where the system does not let programs do this, such as on iOS and
//! Android, or when the device has no such control.

#[cfg(target_os = "linux")]
#[path = "alsa.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "core_audio.rs"]
mod system;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
#[path = "none.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

/// From 0 to 1, as the system's own slider shows it.
pub fn get() -> Option<f32> {
    system::get()
}

pub fn set(volume: f32) -> Option<()> {
    system::set(volume.clamp(0.0, 1.0))
}

pub fn is_muted() -> Option<bool> {
    system::is_muted()
}

pub fn set_muted(is_muted: bool) -> Option<()> {
    system::set_muted(is_muted)
}
