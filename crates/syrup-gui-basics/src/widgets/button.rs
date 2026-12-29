use syrup_graphics::Fonts;
use syrup_graphics::geometry::{Point, Size};

use super::{control_size, is_enter};
use crate::{
    AccessAction, Component, Context, Description, Event, Paint, PointerButton, Role, Theme, Value,
};

type Click = dyn FnMut(&mut Context<'_>);

/// Runs something when it is clicked.
pub struct Button {
    text: String,
    click: Option<Box<Click>>,
}

impl std::fmt::Debug for Button {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Button")
            .field("text", &self.text)
            .finish_non_exhaustive()
    }
}

impl Button {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            click: None,
        }
    }

    pub fn on_click(mut self, click: impl FnMut(&mut Context<'_>) + 'static) -> Self {
        self.click = Some(Box::new(click));
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, context: &mut Context<'_>) {
        self.text = text.into();
        context.repaint();
        context.size_changed();
    }
}

/// Whether an event clicks a component. `None` if the event has nothing to do with clicks.
fn is_click(event: &Event, context: &Context<'_>) -> Option<bool> {
    match event {
        Event::Down(pointer) => (pointer.button == PointerButton::Left).then_some(false),
        Event::Up(pointer) => Some(context.size().to_rect().contains(pointer.position)),
        Event::KeyDown(press) => is_enter(press).then_some(true),
        _ => None,
    }
}

impl Component for Button {
    fn paint(&mut self, paint: &mut Paint<'_>) {
        paint.theme.look.button(paint, &self.text);
    }

    fn measure(&self, fonts: &mut Fonts, theme: &Theme, _width: Option<f64>) -> Size {
        let size = control_size(fonts, &self.text, theme);
        Size::new(size.width + 24.0, size.height)
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        let is_click = is_click(event, context);
        if is_click == Some(true)
            && let Some(click) = &mut self.click
        {
            click(context);
        }
        is_click.is_some()
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Button, self.text.as_str()))
    }

    fn act(
        &mut self,
        _part: Option<u32>,
        action: &AccessAction,
        context: &mut Context<'_>,
    ) -> bool {
        if *action != AccessAction::Press {
            return false;
        }
        if let Some(click) = &mut self.click {
            click(context);
        }
        true
    }

    fn drags(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

/// Turns a value on or off.
pub struct Toggle {
    text: String,
    value: Box<dyn Value>,
    shown: bool,
    change: Option<Box<Change>>,
}

type Change = dyn FnMut(bool, &mut Context<'_>);

impl std::fmt::Debug for Toggle {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Toggle")
            .field("text", &self.text)
            .field("is_on", &self.is_on())
            .finish_non_exhaustive()
    }
}

impl Toggle {
    pub fn new(text: impl Into<String>, value: impl Value) -> Self {
        Self {
            text: text.into(),
            shown: value.position() >= 0.5,
            value: Box::new(value),
            change: None,
        }
    }

    /// Runs after the user changed the value.
    pub fn on_change(mut self, change: impl FnMut(bool, &mut Context<'_>) + 'static) -> Self {
        self.change = Some(Box::new(change));
        self
    }

    fn flip(&mut self, context: &mut Context<'_>) {
        let is_on = !self.is_on();
        self.value.begin();
        self.value.set_position(f64::from(u8::from(is_on)));
        self.value.end();
        context.repaint();
        if let Some(change) = &mut self.change {
            change(is_on, context);
        }
    }

    pub fn is_on(&self) -> bool {
        self.value.position() >= 0.5
    }
}

impl Component for Toggle {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        self.shown = self.is_on();
        paint.theme.look.toggle(paint, &self.text, self.shown);
    }

    fn measure(&self, fonts: &mut Fonts, theme: &Theme, _width: Option<f64>) -> Size {
        let size = control_size(fonts, &self.text, theme);
        let switch = (f64::from(theme.text.size) + 4.0) * 1.8;
        Size::new(size.width + switch + 10.0, size.height)
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Frame(_) => {
                if self.shown != self.is_on() {
                    context.repaint();
                }
                return true;
            }
            Event::Down(pointer) if pointer.button == PointerButton::Right => {
                return self.value.show_menu(in_window(context, pointer.position));
            }
            _ => {}
        }
        let is_click = is_click(event, context);
        if is_click == Some(true) {
            self.flip(context);
        }
        is_click.is_some()
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let name = if self.text.is_empty() {
            self.value.name()
        } else {
            self.text.clone()
        };
        let mut shown = Description::new(Role::Switch, name);
        shown.is_on = Some(self.is_on());
        Some(shown)
    }

    fn act(
        &mut self,
        _part: Option<u32>,
        action: &AccessAction,
        context: &mut Context<'_>,
    ) -> bool {
        if *action == AccessAction::Press {
            self.flip(context);
        }
        *action == AccessAction::Press
    }

    fn drags(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}

pub(super) fn in_window(context: &Context<'_>, point: Point) -> Point {
    context.tree.position(context.id()) + point.to_vec2()
}
