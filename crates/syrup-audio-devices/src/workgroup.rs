use cpal::Device;
use syrup_rt::Workgroup;

/// The workgroup that the audio thread of a device belongs to.
#[cfg(target_os = "macos")]
pub(crate) fn of(device: &Device) -> Option<Workgroup> {
    use std::ffi::c_void;
    use std::ptr::{self, NonNull};

    use cpal::traits::DeviceTrait;
    use objc2_core_audio::{
        AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress,
        kAudioDevicePropertyIOThreadOSWorkgroup, kAudioHardwarePropertyTranslateUIDToDevice,
        kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    };
    use objc2_core_foundation::CFString;

    unsafe extern "C" {
        fn os_release(object: *mut c_void);
    }

    let address = |selector| AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let uid = CFString::from_str(device.id().ok()?.id());
    let uid: *const CFString = &raw const *uid;
    let mut object: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: this property takes a string and gives the number of a device, and every pointer is
    // valid for the call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            kAudioObjectSystemObject as AudioObjectID,
            NonNull::from(&address(kAudioHardwarePropertyTranslateUIDToDevice)),
            size_of::<*const CFString>() as u32,
            (&raw const uid).cast(),
            NonNull::from(&mut size),
            NonNull::from(&mut object).cast(),
        )
    };
    if status != 0 || object == 0 {
        return None;
    }
    let mut group: *mut c_void = ptr::null_mut();
    let mut size = size_of::<*mut c_void>() as u32;
    // SAFETY: this property gives a workgroup, and every pointer is valid for the call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address(kAudioDevicePropertyIOThreadOSWorkgroup)),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut group).cast(),
        )
    };
    if status != 0 || group.is_null() {
        return None;
    }
    // SAFETY: the caller owns the workgroup, and `from_raw` keeps its own share.
    unsafe {
        let workgroup = Workgroup::from_raw(group);
        os_release(group);
        workgroup
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn of(_device: &Device) -> Option<Workgroup> {
    None
}
