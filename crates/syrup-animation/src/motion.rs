/// Whether animations move.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    /// Follows [`prefers_reduced_motion`].
    #[default]
    System,
    Full,
    /// Shows only the end of each animation.
    Reduced,
}

impl Motion {
    pub fn is_reduced(self) -> bool {
        match self {
            Self::System => prefers_reduced_motion(),
            Self::Full => false,
            Self::Reduced => true,
        }
    }
}

/// Whether the user turned animations off in the settings of the system.
///
/// Android has no such setting that a library can read by itself. Linux needs a desktop that
/// shares its settings over X11.
pub fn prefers_reduced_motion() -> bool {
    system::prefers_reduced_motion()
}

#[cfg(windows)]
mod system {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    pub(super) fn prefers_reduced_motion() -> bool {
        let mut is_animated = 1i32;
        let result: *mut i32 = &mut is_animated;
        // SAFETY: This setting writes one 32-bit number to a place that lives long enough.
        let is_read =
            unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, result.cast(), 0) };
        is_read != 0 && is_animated == 0
    }
}

#[cfg(target_os = "macos")]
mod system {
    pub(super) fn prefers_reduced_motion() -> bool {
        objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }
}

#[cfg(target_os = "ios")]
mod system {
    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        safe fn UIAccessibilityIsReduceMotionEnabled() -> bool;
    }

    pub(super) fn prefers_reduced_motion() -> bool {
        UIAccessibilityIsReduceMotionEnabled()
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

    const SETTING: &[u8] = b"Gtk/EnableAnimations";
    const FRESH: Duration = Duration::from_secs(2);

    pub(super) fn prefers_reduced_motion() -> bool {
        static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((_, is_reduced)) = last.filter(|(time, _)| time.elapsed() < FRESH) {
            return is_reduced;
        }
        let is_reduced = read().and_then(|bytes| find(&bytes)) == Some(0);
        *last = Some((Instant::now(), is_reduced));
        is_reduced
    }

    /// Reads what the desktop shares through the XSETTINGS protocol.
    fn read() -> Option<Vec<u8>> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let atom = |name: String| {
            let atom = connection.intern_atom(false, name.as_bytes()).ok()?;
            Some(atom.reply().ok()?.atom)
        };
        let selection = atom(format!("_XSETTINGS_S{screen}"))?;
        let settings = atom("_XSETTINGS_SETTINGS".to_owned())?;
        let owner = connection.get_selection_owner(selection).ok()?;
        let owner = owner.reply().ok()?.owner;
        let _ = connection.flush();
        let any = u32::from(AtomEnum::ANY);
        let property = connection.get_property(false, owner, settings, any, 0, 1 << 16);
        Some(property.ok()?.reply().ok()?.value)
    }

    fn find(bytes: &[u8]) -> Option<u32> {
        let is_big = *bytes.first()? != 0;
        let short = |at: usize| -> Option<usize> {
            let bytes: [u8; 2] = bytes.get(at..at + 2)?.try_into().ok()?;
            let number = if is_big {
                u16::from_be_bytes(bytes)
            } else {
                u16::from_le_bytes(bytes)
            };
            Some(number.into())
        };
        let long = |at: usize| -> Option<u32> {
            let bytes: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
            Some(if is_big {
                u32::from_be_bytes(bytes)
            } else {
                u32::from_le_bytes(bytes)
            })
        };
        let mut at = 12;
        for _ in 0..long(8)? {
            let kind = *bytes.get(at)?;
            let length = short(at + 2)?;
            let name = bytes.get(at + 4..at + 4 + length)?;
            let value = at + 4 + length.next_multiple_of(4) + 4;
            if kind == 0 && name == SETTING {
                return long(value);
            }
            at = match kind {
                0 => value + 4,
                1 => value + 4 + (long(value)? as usize).next_multiple_of(4),
                2 => value + 8,
                _ => return None,
            };
        }
        None
    }
}

#[cfg(not(any(windows, target_vendor = "apple", target_os = "linux")))]
mod system {
    pub(super) fn prefers_reduced_motion() -> bool {
        false
    }
}
