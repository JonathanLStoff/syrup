use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use syrup_audio_processors_headless::{
    Editor, EditorBounds, EditorHost, EditorWindow, PluginError, PresetManager,
};
use syrup_core::json::Value;

use crate::assets::{Files, Pages};
use crate::bridge::{Bridge, Receive, WebEvents};
#[cfg(windows)]
use crate::controls::Controls;
#[cfg(target_os = "linux")]
use crate::live::run_gtk;
use crate::live::{Live, Setup};
use crate::page::WebPage;
use crate::presets::SharedPresets;
use crate::telemetry::Telemetry;

enum Shown {
    Page(Live),
    #[cfg(windows)]
    Controls(Controls),
}

struct Open {
    bridge: Rc<Bridge>,
    shown: Shown,
}

/// A plugin window that shows a web page, such as a React app.
pub struct WebEditor {
    setup: Setup,
    size: (u32, u32),
    limits: Option<((u32, u32), (u32, u32))>,
    events: WebEvents,
    receive: Option<Receive>,
    presets: Option<SharedPresets>,
    open: Option<Open>,
}

impl std::fmt::Debug for WebEditor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WebEditor")
            .field("plugin", &self.setup.plugin)
            .field("size", &self.size)
            .field("is_open", &self.open.is_some())
            .finish_non_exhaustive()
    }
}

impl WebEditor {
    /// Shows `index.html` from `files`, which pairs each path with its contents.
    ///
    /// The vendor names the folder on this computer where the WebView keeps its data. Plugins of
    /// one vendor share it, which saves memory.
    pub fn new(vendor: &str, plugin: &str, files: Files) -> Self {
        Self {
            setup: Setup {
                vendor: vendor.to_owned(),
                plugin: plugin.to_owned(),
                pages: Pages::Files(files),
                dev_server: None,
                telemetry: Telemetry::default(),
                scripts: Vec::new(),
                is_isolated: false,
            },
            size: (640, 400),
            limits: None,
            events: WebEvents::default(),
            receive: None,
            presets: None,
            open: None,
        }
    }

    /// Shows a page with a control for every parameter.
    pub fn generic(vendor: &str, plugin: &str) -> Self {
        let mut editor = Self::new(vendor, plugin, &[])
            .resizable((320, 200), (1600, 1200))
            .phone((280, 160));
        editor.setup.pages = Pages::Generic;
        editor
    }

    /// Adds keys that play the plugin to the page of [`WebEditor::generic`].
    pub fn with_keyboard(self) -> Self {
        self.script("window.syrupHasKeyboard = true")
    }

    /// Runs the page apart from the vendor's other plugins, with its own stored data. This uses
    /// more memory.
    pub fn isolated(mut self) -> Self {
        self.setup.is_isolated = true;
        self
    }

    /// The first size of the window, in points.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = (width, height);
        self
    }

    /// Lets the user resize the window between two sizes, in points.
    pub fn resizable(mut self, smallest: (u32, u32), largest: (u32, u32)) -> Self {
        let largest = (largest.0.max(smallest.0), largest.1.max(smallest.1));
        self.limits = Some((smallest, largest));
        self
    }

    /// Says that the page has a layout for phones and tablets, down to this size in points. It
    /// then fills the screen there. Other pages are shown in one of their usual sizes, made smaller
    /// until they fit.
    pub fn phone(mut self, smallest: (u32, u32)) -> Self {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            self.limits = Some((smallest, (u32::MAX, u32::MAX)));
        }
        self
    }

    /// Loads the page from a local server such as `http://localhost:5173` in debug builds, so
    /// that changes appear without rebuilding. Release builds ignore it, and debug builds show
    /// the embedded files when the server does not run.
    pub fn dev_server(mut self, url: &str) -> Self {
        if cfg!(debug_assertions) {
            self.setup.dev_server = Some(url.trim_end_matches('/').to_owned());
        }
        self
    }

    /// Receives what the page sends with `syrup.send(name, data)`.
    pub fn on_message(mut self, receive: impl Fn(&str, &Value, &WebEvents) + 'static) -> Self {
        self.receive = Some(Rc::new(receive));
        self
    }

    /// Lets the page list, load and save presets, for example with `<syrup-preset-bar>`.
    pub fn presets(mut self, presets: Rc<RefCell<PresetManager>>) -> Self {
        self.presets = Some(presets);
        self
    }

    /// Runs JavaScript in every page before the page's own scripts.
    pub fn script(mut self, script: &str) -> Self {
        self.setup.scripts.push(script.to_owned());
        self
    }

    /// Offers live numbers, such as levels or a waveform, under a name.
    ///
    /// While the page shows them, `read` is called for every frame and appends the
    /// current numbers. Some systems call it on a thread of the WebView. It stops while the window is hidden.
    pub fn telemetry(self, name: &str, read: impl FnMut(&mut Vec<f32>) + Send + 'static) -> Self {
        self.setup.telemetry.add(name, Box::new(read));
        self
    }

    /// Prepares the page for a WebView that another library made.
    ///
    /// `post` is a JavaScript function that sends a text to [`WebPage::message`], and
    /// `connections` lists what else the page may connect to, as in a content security policy.
    pub fn page(&self, host: Rc<dyn EditorHost>, post: &str, connections: &str) -> WebPage {
        self.setup
            .page(&Rc::new(self.bridge(host)), post, connections)
    }

    fn bridge(&self, host: Rc<dyn EditorHost>) -> Bridge {
        let (events, receive) = (self.events.clone(), self.receive.clone());
        Bridge::new(host, events, receive, self.presets.clone())
    }

    /// Sends events to the page.
    pub fn events(&self) -> WebEvents {
        self.events.clone()
    }
}

impl Editor for WebEditor {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn can_resize(&self) -> bool {
        self.limits.is_some()
    }

    fn constrain(&self, width: u32, height: u32) -> (u32, u32) {
        match self.limits {
            Some((smallest, largest)) => (
                width.clamp(smallest.0, largest.0),
                height.clamp(smallest.1, largest.1),
            ),
            None => self.size,
        }
    }

    fn open(&mut self, window: EditorWindow, host: Rc<dyn EditorHost>) -> Result<(), PluginError> {
        let bridge = Rc::new(self.bridge(host));
        let page = Live::open(&self.setup, window, &bridge);
        let shown = page.map(Shown::Page);
        #[cfg(windows)]
        let shown = shown.or_else(|error| self.open_controls(window, &bridge, error));
        self.open = Some(Open {
            shown: shown?,
            bridge,
        });
        Ok(())
    }

    fn close(&mut self) {
        if let Some(open) = self.open.take() {
            open.bridge.release();
            drop(open);
            #[cfg(target_os = "linux")]
            run_gtk();
        }
    }

    fn set_bounds(&mut self, bounds: EditorBounds) {
        match self.open.as_ref().map(|open| &open.shown) {
            Some(Shown::Page(page)) => page.set_bounds(bounds),
            #[cfg(windows)]
            Some(Shown::Controls(controls)) => controls.set_bounds(bounds),
            None => {}
        }
    }

    fn set_visible(&mut self, visible: bool) {
        match self.open.as_ref().map(|open| &open.shown) {
            Some(Shown::Page(page)) => page.set_visible(visible),
            #[cfg(windows)]
            Some(Shown::Controls(controls)) => controls.set_visible(visible),
            None => {}
        }
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }
}

impl WebEditor {
    #[cfg(windows)]
    fn open_controls(
        &self,
        window: EditorWindow,
        bridge: &Rc<Bridge>,
        error: PluginError,
    ) -> Result<Shown, PluginError> {
        let is_missing = wry::webview_version().is_err();
        let message = if is_missing {
            let until_then = if bridge.params().is_empty() {
                ""
            } else {
                " Until then, you can use these controls."
            };
            format!(
                "{} needs Microsoft WebView2 to show its window. Install it, then open this \
                 window again.{until_then}",
                self.setup.plugin
            )
        } else {
            format!(
                "The window of {} could not open: {error}",
                self.setup.plugin
            )
        };
        Controls::open(window, Rc::clone(bridge), &message, is_missing)
            .map(Shown::Controls)
            .ok_or(error)
    }
}
