use std::rc::Rc;

pub use raw_window_handle::RawWindowHandle;

use crate::{ParamEdit, ParamStore, PluginError};

/// What an open editor may ask of its plugin and the host. Use it on the interface thread.
pub trait EditorHost {
    fn params(&self) -> &ParamStore;

    /// Applies a change the user made and passes it to the host.
    /// Put `Begin` before the first change of a gesture and `End` after the last.
    fn edit(&self, edit: ParamEdit);

    /// Tells the host that [`crate::Plugin::save_extra`] returns something new, so that it asks to
    /// save the project. Parameters do this by themselves. Hosts that compare the state when they
    /// close need no message.
    fn state_changed(&self) {}

    /// Asks the host for another window size in points. Returns `false` if it refuses.
    fn request_size(&self, width: u32, height: u32) -> bool;

    /// Shows the host's own menu for a parameter, or for the whole plugin. The position is in
    /// points from the top left of the editor. Returns `false` if the host has no menu.
    fn show_menu(&self, index: Option<usize>, x: u32, y: u32) -> bool {
        let _ = (index, x, y);
        false
    }

    /// Whether the keyboard goes back to the host after each click, so that its shortcuts work.
    fn wants_keyboard(&self) -> bool {
        true
    }
}

/// The window an editor opens in.
#[derive(Clone, Copy, Debug)]
pub struct EditorWindow {
    pub parent: RawWindowHandle,
    pub bounds: EditorBounds,
}

/// The size of an editor in the units of its parent window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorBounds {
    pub width: u32,
    pub height: u32,
    /// How much larger to draw than the system already does for this screen.
    pub zoom: f64,
}

/// The contents of a plugin window. Every call comes on the interface thread.
///
/// Hosts can open and close one editor many times.
pub trait Editor {
    /// The size it starts with, in points.
    fn size(&self) -> (u32, u32);

    fn can_resize(&self) -> bool {
        false
    }

    /// The nearest size it can have, in points.
    fn constrain(&self, width: u32, height: u32) -> (u32, u32) {
        let _ = (width, height);
        self.size()
    }

    /// Fills the parent window. The host may close the editor again before this returns.
    fn open(&mut self, window: EditorWindow, host: Rc<dyn EditorHost>) -> Result<(), PluginError>;
    fn close(&mut self);
    fn set_bounds(&mut self, bounds: EditorBounds);
    fn set_visible(&mut self, visible: bool);

    /// The editor itself, for shells that show its content in a window of their own.
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }
}
