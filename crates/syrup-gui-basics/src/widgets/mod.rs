mod button;
mod combo_box;
mod keyboard;
mod label;
mod list;
mod menu;
mod menu_bar;
mod panel;
mod popover;
mod scroll;
mod shader_view;
mod slider;
mod table;
mod text_field;
mod tree_view;
mod visuals;

pub use button::{Button, Toggle};
pub use combo_box::ComboBox;
pub use keyboard::{KeyEvent, Keyboard};
pub use label::Label;
pub use list::{List, Row, Rows, Selection};
#[cfg(all(feature = "window", any(windows, target_os = "macos")))]
pub(crate) use menu::Kind;
pub use menu::{Menu, MenuItem};
pub use menu_bar::MenuBar;
#[cfg(all(
    feature = "window",
    any(windows, target_os = "macos", target_os = "linux")
))]
pub(crate) use menu_bar::{Menus, run_shortcut};
pub use panel::{Align, Item, Justify, Panel, Track};
pub use popover::Popover;
pub use scroll::ScrollView;
pub use shader_view::ShaderView;
pub use slider::Slider;
pub use table::{Cells, Column, Table};
pub use text_field::TextField;
pub use tree_view::{Nodes, TreeRows, TreeView};
pub use visuals::{Goniometer, Meter, Scope, SpectrumView, WaveformView};

use syrup_graphics::geometry::Size;
use syrup_graphics::{Fonts, TextStyle};

use crate::{Key, KeyPress, NamedKey, Theme};

/// How high a line with a frame around it is.
/// How high a control with one line of text is.
fn line_height(theme: &Theme) -> f64 {
    let lines = if theme.is_touch { 2.6 } else { 2.0 };
    (f64::from(theme.text.size) * lines).round()
}

fn text_height(style: &TextStyle) -> f64 {
    (f64::from(style.size) * 2.0).round()
}

/// The size of a control around its text.
fn control_size(fonts: &mut Fonts, text: &str, theme: &Theme) -> Size {
    let width = text_size(fonts, text, &theme.text).width;
    Size::new(width, line_height(theme))
}

fn text_size(fonts: &mut Fonts, text: &str, style: &TextStyle) -> Size {
    let width = fonts.text(text, style, None).size().width;
    Size::new(width.ceil(), text_height(style))
}

fn is_enter(press: &KeyPress) -> bool {
    press.key == Key::Named(NamedKey::Enter) && !press.is_repeat
}
