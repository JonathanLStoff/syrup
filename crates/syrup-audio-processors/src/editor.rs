use std::any::Any;
use std::rc::Rc;
use std::sync::Arc;

use syrup_audio_processors_headless::{
    Editor, EditorBounds, EditorHost, EditorWindow, PluginError,
};
use syrup_gui_basics::graphics::Color;
use syrup_gui_basics::{ChildWindow, Component, Tree, WindowOptions};

use crate::EditorLink;

type Build = dyn Fn(EditorLink) -> Tree + Send + Sync;

/// A plugin window made of native components.
///
/// ```no_run
/// use syrup_audio_processors::{EditorLink, NativeEditor};
/// use syrup_gui_basics::{Component, Paint};
///
/// struct Panel(EditorLink);
///
/// impl Component for Panel {
///     fn paint(&mut self, paint: &mut Paint<'_>) {
///         let level = self.0.params().get(0);
///         # let _ = (level, paint);
///     }
/// }
///
/// let editor = NativeEditor::new(400, 300, Panel);
/// ```
pub struct NativeEditor {
    size: (u32, u32),
    limits: Option<((u32, u32), (u32, u32))>,
    background: Color,
    build: Arc<Build>,
    open: Option<(ChildWindow, EditorLink)>,
}

impl std::fmt::Debug for NativeEditor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NativeEditor")
            .field("size", &self.size)
            .field("is_open", &self.open.is_some())
            .finish_non_exhaustive()
    }
}

impl NativeEditor {
    /// Makes an editor with a size in points. `build` makes the component that fills it, each
    /// time the window opens.
    pub fn new<T: Component>(
        width: u32,
        height: u32,
        build: impl Fn(EditorLink) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            size: (width, height),
            limits: None,
            background: Color::from_rgb8(24, 24, 27),
            build: Arc::new(move |link| Tree::new(build(link))),
            open: None,
        }
    }

    /// Lets the user change the size between two limits.
    pub fn resizable(mut self, smallest: (u32, u32), largest: (u32, u32)) -> Self {
        self.limits = Some((smallest, largest));
        self
    }

    /// Says that the components have a layout for phones and tablets, down to this size in points.
    /// They then fill the screen there. Other windows are shown in one of their usual sizes, made
    /// smaller until they fit.
    pub fn phone(mut self, smallest: (u32, u32)) -> Self {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            self.limits = Some((smallest, (u32::MAX, u32::MAX)));
        }
        self
    }

    /// The color behind all components.
    pub fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }
}

impl Editor for NativeEditor {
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
        let link = EditorLink::open(host);
        let options = WindowOptions {
            parent: window.parent,
            size: (window.bounds.width, window.bounds.height),
            zoom: window.bounds.zoom,
            background: self.background,
        };
        let (build, inner) = (Arc::clone(&self.build), link.clone());
        match ChildWindow::open(options, move || build(inner)) {
            Ok(window) => {
                self.open = Some((window, link));
                Ok(())
            }
            Err(error) => {
                link.close();
                Err(error.into())
            }
        }
    }

    fn close(&mut self) {
        if let Some((window, link)) = self.open.take() {
            drop(window);
            link.close();
        }
    }

    fn set_bounds(&mut self, bounds: EditorBounds) {
        if let Some((window, _)) = &self.open {
            window.set_size((bounds.width, bounds.height), bounds.zoom);
        }
    }

    fn set_visible(&mut self, visible: bool) {
        if let Some((window, _)) = &self.open {
            window.set_visible(visible);
        }
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        Some(self)
    }
}

impl Drop for NativeEditor {
    fn drop(&mut self) {
        self.close();
    }
}
