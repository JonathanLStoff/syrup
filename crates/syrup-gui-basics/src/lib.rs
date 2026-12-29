//! Native interfaces out of components.
//!
//! A [`Tree`] owns all components of a window. A component gets a [`Handle`], which is small and
//! can be copied everywhere. While a component handles an event, it can change all others through
//! its [`Context`].

mod access;
#[cfg(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
))]
mod access_bridge;
#[cfg(all(feature = "window", target_os = "macos"))]
mod access_macos;
#[cfg(all(feature = "window", any(windows, target_os = "macos")))]
mod app_menu;
mod clipboard;
mod component;
mod input;
#[cfg(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
))]
mod popup;
mod shortcut;
mod theme;
mod tree;
mod value;
mod widgets;
#[cfg(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
))]
mod window;
#[cfg(all(feature = "window", target_os = "ios"))]
#[path = "window_ios.rs"]
mod window;

pub use access::{AccessAction, AccessNode, AccessNumber, AccessPart, Description, Role};
pub use component::{Component, Context, Paint};
pub use cursor_icon::CursorIcon;
pub use input::{Event, KeyPress, Pointer, PointerButton, PointerKind, Wheel, Zoom};
pub use keyboard_types::{Key, Modifiers, NamedKey};
pub use shortcut::Shortcut;
pub use syrup_animation as animation;
pub use syrup_graphics as graphics;
pub use theme::{Colors, Look, MenuLine, SliderShape, SliderState, StandardLook, Theme};
pub use tree::{ComponentId, Handle, PaintRecord, Tree};
pub use value::{Choice, Number, Value};
pub use widgets::{
    Align, Button, Cells, Column, ComboBox, Goniometer, Item, Justify, KeyEvent, Keyboard, Label,
    List, Menu, MenuBar, MenuItem, Meter, Nodes, Panel, Popover, Row, Rows, Scope, ScrollView,
    Selection, ShaderView, Slider, SpectrumView, Table, TextField, Toggle, Track, TreeRows,
    TreeView, WaveformView,
};
#[cfg(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
))]
pub use window::AppWindow;
#[cfg(all(
    feature = "window",
    any(windows, target_os = "ios", target_os = "macos", target_os = "linux")
))]
pub use window::{ChildWindow, WindowError, WindowOptions};
