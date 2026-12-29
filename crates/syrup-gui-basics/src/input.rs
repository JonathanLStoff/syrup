use std::time::Duration;

use keyboard_types::{Key, Modifiers};
use syrup_graphics::geometry::{Point, Vec2};

/// Something that happens to a component. Positions count from its top left corner, in points.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Event {
    /// The pointer came over the component or one of its children.
    Enter,
    Leave,
    Move(Pointer),
    /// A button or a finger went down. Whoever handles it gets all [`Event::Drag`] events and the
    /// [`Event::Up`] of this pointer, also outside of its bounds.
    Down(Pointer),
    Drag(Pointer),
    Up(Pointer),
    /// The system took the pointer away. No [`Event::Up`] follows.
    Cancel,
    Wheel(Wheel),
    /// Two fingers moved apart or together.
    Zoom(Zoom),
    KeyDown(KeyPress),
    KeyUp(KeyPress),
    /// Typed text, also from an input method.
    Text(String),
    FocusGained,
    FocusLost,
    /// The screen shows a new picture. Only for components that asked for it with
    /// [`crate::Context::set_animated`]. Holds the time since the last one.
    Frame(Duration),
}

impl Event {
    /// The same event, counted from another corner.
    pub(crate) fn moved(&self, by: Vec2) -> Self {
        let mut event = self.clone();
        match &mut event {
            Self::Move(pointer) | Self::Down(pointer) | Self::Drag(pointer) | Self::Up(pointer) => {
                pointer.position += by;
            }
            Self::Wheel(wheel) => wheel.position += by,
            Self::Zoom(zoom) => zoom.position += by,
            _ => {}
        }
        event
    }
}

/// A mouse, a finger or a pen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    /// Tells fingers apart.
    pub id: u64,
    pub kind: PointerKind,
    pub position: Point,
    pub button: PointerButton,
    /// From 0 to 1. Always 1 for a mouse.
    pub pressure: f32,
    /// How far a pen leans to the right and to the bottom, in degrees.
    pub tilt: (f32, f32),
    /// 2 for a double click. The tree counts this.
    pub clicks: u32,
    pub modifiers: Modifiers,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            id: 0,
            kind: PointerKind::Mouse,
            position: Point::ZERO,
            button: PointerButton::Left,
            pressure: 1.0,
            tilt: (0.0, 0.0),
            clicks: 1,
            modifiers: Modifiers::empty(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Mouse,
    Touch,
    Pen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    /// The main button. Also a finger or the tip of a pen.
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// Scrolling with a wheel or a trackpad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub position: Point,
    /// How far the content moves to the right and to the bottom, in points.
    pub delta: Vec2,
    /// Whether it comes from a trackpad instead of a wheel with steps.
    pub is_smooth: bool,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    /// The middle between the fingers.
    pub position: Point,
    /// How much larger the content becomes. 1 is no change.
    pub factor: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyPress {
    pub key: Key,
    pub modifiers: Modifiers,
    /// Whether the key is only held down.
    pub is_repeat: bool,
}

impl KeyPress {
    /// Whether Ctrl is held on Windows and Linux, or Command on Apple systems.
    pub fn has_command(&self) -> bool {
        let command = if cfg!(target_vendor = "apple") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        self.modifiers.contains(command)
    }
}
