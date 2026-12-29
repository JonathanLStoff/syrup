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

#[cfg(not(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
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
