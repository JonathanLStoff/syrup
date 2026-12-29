use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

/// Runs `work` with the volume control of the default device.
fn with<R>(work: impl FnOnce(&IAudioEndpointVolume) -> windows::core::Result<R>) -> Option<R> {
    // SAFETY: COM is ready on this thread while the interfaces live, and each successful start is
    // ended once. A thread that uses another model already has COM ready.
    unsafe {
        let is_started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = (|| {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            work(&device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?)
        })();
        if is_started {
            CoUninitialize();
        }
        result.ok()
    }
}

pub(super) fn get() -> Option<f32> {
    // SAFETY: the interface is live during the call.
    with(|volume| unsafe { volume.GetMasterVolumeLevelScalar() })
}

pub(super) fn set(level: f32) -> Option<()> {
    // SAFETY: the interface is live during the call.
    with(|volume| unsafe { volume.SetMasterVolumeLevelScalar(level, std::ptr::null()) })
}

pub(super) fn is_muted() -> Option<bool> {
    // SAFETY: the interface is live during the call.
    with(|volume| unsafe { volume.GetMute() }).map(|muted| muted.as_bool())
}

pub(super) fn set_muted(is_muted: bool) -> Option<()> {
    // SAFETY: the interface is live during the call.
    with(|volume| unsafe { volume.SetMute(is_muted, std::ptr::null()) })
}
