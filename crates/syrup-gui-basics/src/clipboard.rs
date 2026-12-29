#[cfg(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
))]
mod system {
    use std::cell::RefCell;

    thread_local! {
        static CLIPBOARD: RefCell<Option<arboard::Clipboard>> = const { RefCell::new(None) };
    }

    fn with<R>(
        run: impl FnOnce(&mut arboard::Clipboard) -> Result<R, arboard::Error>,
    ) -> Option<R> {
        CLIPBOARD.with_borrow_mut(|clipboard| {
            if clipboard.is_none() {
                *clipboard = arboard::Clipboard::new().ok();
            }
            run(clipboard.as_mut()?).ok()
        })
    }

    pub(crate) fn copy(text: &str) {
        if with(|clipboard| clipboard.set_text(text)).is_none() {
            tracing::warn!("the clipboard did not take the text");
        }
    }

    pub(crate) fn paste() -> Option<String> {
        with(arboard::Clipboard::get_text)
    }
}

#[cfg(all(feature = "window", target_os = "ios"))]
mod system {
    use objc2_foundation::NSString;
    use objc2_ui_kit::UIPasteboard;

    pub(crate) fn copy(text: &str) {
        let text = NSString::from_str(text);
        // SAFETY: the clipboard takes every text.
        unsafe { UIPasteboard::generalPasteboard().setString(Some(&text)) };
    }

    pub(crate) fn paste() -> Option<String> {
        // SAFETY: the clipboard gives a copy of its text.
        let text = unsafe { UIPasteboard::generalPasteboard().string() };
        text.map(|text| text.to_string())
    }
}

#[cfg(not(all(
    feature = "window",
    any(windows, target_os = "ios", target_os = "macos", target_os = "linux")
)))]
mod system {
    use std::cell::RefCell;

    thread_local! {
        static COPIED: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub(crate) fn copy(text: &str) {
        COPIED.set(Some(text.to_owned()));
    }

    pub(crate) fn paste() -> Option<String> {
        COPIED.with_borrow(Clone::clone)
    }
}

pub(crate) use system::{copy, paste};
