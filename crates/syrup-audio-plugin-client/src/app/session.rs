use block2::RcBlock;
use objc2_avf_audio::{
    AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayAndRecord,
    AVAudioSessionCategoryPlayback, AVAudioSessionRecordPermission,
};
use objc2_foundation::{NSBundle, ns_string};
use syrup_audio_devices::{AudioSettings, DeviceChoice};

/// Tells iOS what the app does with sound. Without this, the switch for silent mode mutes the app
/// and it has no input.
pub(super) fn prepare(settings: &AudioSettings) {
    let has_input = settings.input != DeviceChoice::Off;
    // SAFETY: the session exists as long as the app, and the names are constants of the system.
    let result = unsafe {
        let session = AVAudioSession::sharedInstance();
        let (category, options) = if has_input {
            (
                AVAudioSessionCategoryPlayAndRecord,
                AVAudioSessionCategoryOptions::MixWithOthers
                    | AVAudioSessionCategoryOptions::DefaultToSpeaker
                    | AVAudioSessionCategoryOptions::AllowBluetoothA2DP,
            )
        } else {
            (
                AVAudioSessionCategoryPlayback,
                AVAudioSessionCategoryOptions::MixWithOthers,
            )
        };
        let Some(category) = category else {
            return;
        };
        if session.category().isEqualToString(category) && session.categoryOptions() == options {
            return;
        }
        session
            .setCategory_withOptions_error(category, options)
            .and_then(|()| session.setActive_error(true))
    };
    if let Err(error) = result {
        eprintln!("SYRUP could not prepare the audio session: {error}");
    }
}

/// What the user said about the microphone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Microphone {
    Allowed,
    Refused,
    NotAsked,
    /// iOS ends an app that asks without a reason in its `Info.plist`.
    HasNoReason,
}

impl Microphone {
    pub(super) fn problem(self) -> Option<&'static str> {
        match self {
            Self::Allowed | Self::NotAsked => None,
            Self::Refused => Some(
                "This app may not use the audio input. Allow the microphone for it in the \
                 Settings app of this device.",
            ),
            Self::HasNoReason => Some(
                "This app cannot use the audio input, because its Info.plist has no \
                 NSMicrophoneUsageDescription.",
            ),
        }
    }
}

#[allow(deprecated)]
pub(super) fn microphone() -> Microphone {
    // SAFETY: the session exists as long as the app.
    let permission = unsafe { AVAudioSession::sharedInstance().recordPermission() };
    if permission == AVAudioSessionRecordPermission::Granted {
        return Microphone::Allowed;
    }
    if permission == AVAudioSessionRecordPermission::Denied {
        return Microphone::Refused;
    }
    let reason = ns_string!("NSMicrophoneUsageDescription");
    match NSBundle::mainBundle().objectForInfoDictionaryKey(reason) {
        Some(_) => Microphone::NotAsked,
        None => Microphone::HasNoReason,
    }
}

/// Asks the user for the microphone. [`microphone`] has the answer later.
#[allow(deprecated)]
pub(super) fn ask_for_microphone() {
    let answered = RcBlock::new(|_| {});
    // SAFETY: the session exists as long as the app, and it keeps the block.
    unsafe { AVAudioSession::sharedInstance().requestRecordPermission(&answered) };
}
