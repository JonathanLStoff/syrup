use winit::window::Window;

use syrup_audio_processors_headless::PluginError;

/// The menu bar of the app.
#[cfg(any(windows, target_os = "macos"))]
pub(super) struct AppMenu {
    menu: muda::Menu,
    settings: muda::MenuItem,
}

#[cfg(any(windows, target_os = "macos"))]
impl AppMenu {
    pub(super) fn new() -> Result<Self, PluginError> {
        use muda::{Menu, MenuItem, PredefinedMenuItem, Submenu};
        let settings = MenuItem::new("Audio and MIDI settings…", true, None);
        let quit = PredefinedMenuItem::quit(None);
        let options = Submenu::with_items("Options", true, &[&settings, &quit])?;
        Ok(Self {
            menu: Menu::with_items(&[&options])?,
            settings,
        })
    }

    #[cfg(windows)]
    pub(super) fn attach(&self, window: &Window) -> Result<(), PluginError> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() {
            let (window, theme) = (handle.hwnd.get(), muda::MenuTheme::Auto);
            // SAFETY: the window is live, and the app keeps the menu until the window is gone.
            unsafe { self.menu.init_for_hwnd_with_theme(window, theme) }?;
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    pub(super) fn attach(&self, _window: &Window) -> Result<(), PluginError> {
        self.menu.init_for_nsapp();
        Ok(())
    }

    /// Whether the user chose the settings since the last call.
    pub(super) fn wants_settings(&self) -> bool {
        let events = muda::MenuEvent::receiver().try_iter();
        events.fold(false, |wants, event| {
            wants | (*self.settings.id() == event.id)
        })
    }
}

/// Menus on Linux need a GTK window, so the settings open from a right click on a control there,
/// or with `--settings`.
#[cfg(not(any(windows, target_os = "macos")))]
pub(super) struct AppMenu;

#[cfg(not(any(windows, target_os = "macos")))]
impl AppMenu {
    pub(super) fn new() -> Result<Self, PluginError> {
        Ok(Self)
    }

    pub(super) fn attach(&self, _window: &Window) -> Result<(), PluginError> {
        Ok(())
    }

    pub(super) fn wants_settings(&self) -> bool {
        false
    }
}
