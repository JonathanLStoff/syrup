use std::ops::Range;

use syrup_graphics::geometry::Rect;

use crate::ComponentId;

/// What a component is for somebody who cannot see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Role {
    #[default]
    Group,
    Window,
    Dialog,
    Label,
    Heading,
    Image,
    Button,
    Switch,
    Slider,
    ComboBox,
    TextField,
    Meter,
    List,
    ListItem,
    Tree,
    TreeItem,
    Table,
    Menu,
    MenuItem,
    MenuBar,
}

/// The number behind a component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccessNumber {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: Option<f64>,
}

/// How screen readers present a component. See [`crate::Component::describe`].
///
/// The role decides what the user can do: buttons can be pressed, sliders can be changed, and so
/// on. Everything ends up in [`crate::Component::act`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Description {
    pub role: Role,
    pub name: String,
    /// What it says besides its name, such as "-6.0 dB".
    pub value: Option<String>,
    pub number: Option<AccessNumber>,
    pub is_on: Option<bool>,
    pub is_selected: Option<bool>,
    /// Whether the lines below it are shown. `None` if there are none.
    pub is_open: Option<bool>,
    pub is_disabled: bool,
    /// How deep a line is inside of others, from 0.
    pub level: Option<usize>,
    /// Its place among all lines from 0, and how many there are.
    pub place: Option<(usize, usize)>,
    /// The selected bytes of the value of a text field. The caret is at the second one.
    pub selection: Option<(usize, usize)>,
    /// Things that the component draws itself, such as the lines of a list.
    pub parts: Vec<AccessPart>,
    /// The part that has the keyboard, if the component has it.
    pub focus: Option<u32>,
}

/// Something in a component that is not a component of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessPart {
    /// Tells it apart from the others. It stays the same as long as the part exists.
    pub id: u32,
    /// In points, from the corner of the component.
    pub area: Rect,
    pub description: Description,
}

impl Description {
    pub fn new(role: Role, name: impl Into<String>) -> Self {
        Self {
            role,
            name: name.into(),
            ..Self::default()
        }
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn number(mut self, number: AccessNumber) -> Self {
        self.number = Some(number);
        self
    }

    pub fn part(mut self, id: u32, area: Rect, description: Self) -> Self {
        self.parts.push(AccessPart {
            id,
            area,
            description,
        });
        self
    }
}

/// What a screen reader asks for.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum AccessAction {
    Press,
    Increase,
    Decrease,
    SetNumber(f64),
    SetText(String),
    /// Selects bytes of a text. The caret goes to the end of the range.
    Select(Range<usize>),
    Open,
    Close,
    /// Scrolls until it can be seen.
    Reveal,
}

/// A component or one of its parts, with everything inside of it.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessNode {
    pub component: ComponentId,
    pub part: Option<u32>,
    /// In points of the window.
    pub area: Rect,
    pub description: Description,
    pub has_focus: bool,
    pub accepts_focus: bool,
    pub children: Vec<Self>,
}
