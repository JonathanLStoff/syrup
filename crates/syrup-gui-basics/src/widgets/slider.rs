use syrup_graphics::Fonts;
use syrup_graphics::geometry::{Point, Rect, Size, Vec2};

use super::button::in_window;
use super::{is_enter, line_height, text_height};
use crate::{
    AccessAction, AccessNumber, Component, Context, CursorIcon, Description, Event, Handle, Key,
    KeyPress, Modifiers, NamedKey, Paint, Pointer, PointerButton, Role, SliderShape, SliderState,
    TextField, Theme, Value, Wheel,
};

/// How far a knob is dragged from one end to the other, in points.
const KNOB: f64 = 56.0;
const KNOB_TRAVEL: f64 = 200.0;
const FINE: f64 = 0.1;
const WHEEL_STEP: f64 = 0.02;
const KEY_STEP: f64 = 0.01;
const PAGE_STEP: f64 = 0.1;

type Change = dyn FnMut(f64, &mut Context<'_>);

struct Held {
    pointer: u64,
    last: Point,
    /// Not rounded to a step, so that slow drags add up.
    position: f64,
}

/// A knob or a straight slider with its value as text below.
///
/// Dragging moves it, Shift makes it finer, a double click resets it, and a double click on the
/// text or the Enter key opens a text field.
pub struct Slider {
    shape: SliderShape,
    value: Box<dyn Value>,
    has_readout: bool,
    held: Option<Held>,
    /// What a trackpad scrolled since the last step.
    scrolled: f64,
    shown: f64,
    entry: Option<Handle<TextField>>,
    change: Option<Box<Change>>,
}

impl std::fmt::Debug for Slider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Slider")
            .field("shape", &self.shape)
            .field("position", &self.value.position())
            .finish_non_exhaustive()
    }
}

impl Slider {
    pub fn new(shape: SliderShape, value: impl Value) -> Self {
        Self {
            shape,
            shown: value.position(),
            value: Box::new(value),
            has_readout: true,
            held: None,
            scrolled: 0.0,
            entry: None,
            change: None,
        }
    }

    pub fn knob(value: impl Value) -> Self {
        Self::new(SliderShape::Knob, value)
    }

    pub fn horizontal(value: impl Value) -> Self {
        Self::new(SliderShape::Horizontal, value)
    }

    pub fn vertical(value: impl Value) -> Self {
        Self::new(SliderShape::Vertical, value)
    }

    pub fn without_readout(mut self) -> Self {
        self.has_readout = false;
        self
    }

    /// Runs after the user changed the value, with the new position from 0 to 1.
    pub fn on_change(mut self, change: impl FnMut(f64, &mut Context<'_>) + 'static) -> Self {
        self.change = Some(Box::new(change));
        self
    }

    pub fn position(&self) -> f64 {
        self.value.position()
    }

    fn areas(&self, size: Size, theme: &Theme) -> (Rect, Rect) {
        let bounds = size.to_rect();
        if !self.has_readout {
            return (bounds, Rect::ZERO);
        }
        let mut split = bounds;
        if self.shape == SliderShape::Horizontal {
            split.x0 = (bounds.x1 - f64::from(theme.text.size) * 5.0).max(0.0);
            return (
                Rect {
                    x1: split.x0,
                    ..bounds
                },
                split,
            );
        }
        split.y0 = (bounds.y1 - text_height(&theme.text) * 0.8).max(0.0);
        (
            Rect {
                y1: split.y0,
                ..bounds
            },
            split,
        )
    }

    fn state<'a>(&self, text: &'a str, size: Size, theme: &Theme) -> SliderState<'a> {
        let (control, readout) = self.areas(size, theme);
        SliderState {
            shape: self.shape,
            value: self.value.position().clamp(0.0, 1.0),
            origin: self.value.origin(),
            control,
            readout,
            text,
        }
    }

    fn set(&mut self, position: f64, context: &mut Context<'_>) {
        let old = self.value.position();
        let mut position = position.clamp(0.0, 1.0);
        if let Some(steps) = self.value.steps().filter(|steps| *steps > 0) {
            position = (position * f64::from(steps)).round() / f64::from(steps);
        }
        if old == position {
            return;
        }
        self.value.set_position(position);
        context.repaint();
        if let Some(change) = &mut self.change {
            change(position, context);
        }
    }

    /// Changes the value outside of a drag.
    fn jump(&mut self, position: f64, context: &mut Context<'_>) {
        if self.held.is_some() {
            return;
        }
        self.value.begin();
        self.set(position, context);
        self.value.end();
    }

    fn release(&mut self) {
        if self.held.take().is_some() {
            self.value.end();
        }
    }

    fn down(&mut self, pointer: &Pointer, context: &mut Context<'_>) -> bool {
        match pointer.button {
            PointerButton::Right => {
                let at = in_window(context, pointer.position);
                return self.value.show_menu(at);
            }
            PointerButton::Left => {}
            _ => return false,
        }
        if self.held.is_some() {
            return true;
        }
        let theme = context.theme();
        let (_, readout) = self.areas(context.size(), &theme);
        let is_double = pointer.clicks == 2;
        if is_double && readout.contains(pointer.position) {
            self.type_value(context);
            return true;
        }
        self.value.begin();
        let mut position = self.value.position();
        if is_double {
            position = self.value.default_position();
        } else if self.shape != SliderShape::Knob && !readout.contains(pointer.position) {
            let track = self.state("", context.size(), &theme).track();
            let thumb = track.p0.lerp(track.p1, position);
            if thumb.distance(pointer.position) > 10.0 {
                let along = track.p1 - track.p0;
                let length = along.hypot2().max(1.0);
                position = (pointer.position - track.p0).dot(along) / length;
            }
        }
        self.set(position, context);
        self.held = Some(Held {
            pointer: pointer.id,
            last: pointer.position,
            position: position.clamp(0.0, 1.0),
        });
        true
    }

    fn drag(&mut self, pointer: &Pointer, context: &mut Context<'_>) {
        let theme = context.theme();
        let track = self.state("", context.size(), &theme).track();
        let Some(held) = self.held.as_mut().filter(|held| held.pointer == pointer.id) else {
            return;
        };
        let moved = pointer.position - held.last;
        held.last = pointer.position;
        let mut moved = match self.shape {
            SliderShape::Knob => -moved.y / KNOB_TRAVEL,
            SliderShape::Horizontal => moved.x / track.p0.distance(track.p1).max(1.0),
            SliderShape::Vertical => -moved.y / track.p0.distance(track.p1).max(1.0),
        };
        if pointer.modifiers.contains(Modifiers::SHIFT) {
            moved *= FINE;
        }
        held.position = (held.position + moved).clamp(0.0, 1.0);
        let position = held.position;
        self.set(position, context);
    }

    fn wheel(&mut self, wheel: &Wheel, context: &mut Context<'_>) -> bool {
        let Vec2 { x, y } = wheel.delta;
        let delta = if y.abs() >= x.abs() { y } else { -x };
        if delta == 0.0 || self.held.is_some() {
            return self.held.is_some();
        }
        let is_fine = wheel.modifiers.contains(Modifiers::SHIFT);
        let fine = if is_fine { FINE } else { 1.0 };
        let step = self
            .value
            .steps()
            .map(|steps| 1.0 / f64::from(steps.max(1)));
        let moved = if wheel.is_smooth {
            self.scrolled += delta / KNOB_TRAVEL * fine;
            let step = step.unwrap_or(0.0);
            if self.scrolled.abs() < step {
                return true;
            }
            std::mem::take(&mut self.scrolled)
        } else {
            delta.signum() * step.unwrap_or(WHEEL_STEP * fine)
        };
        self.jump(self.value.position() + moved, context);
        true
    }

    fn key(&mut self, press: &KeyPress, context: &mut Context<'_>) -> bool {
        let others = !Modifiers::SHIFT & (Modifiers::ALT | Modifiers::CONTROL | Modifiers::META);
        if press.modifiers.intersects(others) {
            return false;
        }
        if is_enter(press) && self.has_readout {
            self.type_value(context);
            return true;
        }
        let is_fine = press.modifiers.contains(Modifiers::SHIFT);
        let fine = if is_fine { FINE } else { 1.0 };
        let step = self
            .value
            .steps()
            .map(|steps| 1.0 / f64::from(steps.max(1)));
        let small = step.unwrap_or(KEY_STEP * fine);
        let position = self.value.position();
        let Key::Named(key) = press.key else {
            return false;
        };
        let position = match key {
            NamedKey::ArrowUp | NamedKey::ArrowRight => position + small,
            NamedKey::ArrowDown | NamedKey::ArrowLeft => position - small,
            NamedKey::PageUp => position + small.max(PAGE_STEP),
            NamedKey::PageDown => position - small.max(PAGE_STEP),
            NamedKey::Home => 0.0,
            NamedKey::End => 1.0,
            NamedKey::Delete | NamedKey::Backspace => self.value.default_position(),
            _ => return false,
        };
        self.jump(position, context);
        true
    }

    fn type_value(&mut self, context: &mut Context<'_>) {
        if self.entry.is_some() {
            return;
        }
        let slider = context.handle::<Self>();
        let text = self.value.text(self.value.position());
        let field = TextField::new(text)
            .centered()
            .numbers()
            .on_finish(move |text, context| {
                let text = text.map(str::to_owned);
                context.tree.update(slider, |slider, context| {
                    slider.finish_entry(text.as_deref(), context);
                });
            });
        let field = context.add(field);
        self.entry = Some(field);
        self.layout(context);
        context.tree.set_focus(Some(field.id()));
        context.tree.update(field, TextField::select_all);
        context.repaint();
    }

    fn finish_entry(&mut self, text: Option<&str>, context: &mut Context<'_>) {
        let Some(field) = self.entry.take() else {
            return;
        };
        if let Some(position) = text.and_then(|text| self.value.parse(text)) {
            self.jump(position, context);
        }
        let had_focus = context.tree.focus() == Some(field.id());
        context.tree.remove(field);
        if had_focus {
            context.focus();
        }
        context.repaint();
    }
}

impl Component for Slider {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn layout(&mut self, context: &mut Context<'_>) {
        if let Some(field) = self.entry {
            let (_, readout) = self.areas(context.size(), &context.theme());
            context.tree.set_bounds(field, readout);
        }
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        self.shown = self.value.position();
        let mut text = String::new();
        if self.has_readout && self.entry.is_none() {
            text = self.value.text(self.shown);
        }
        let theme = paint.theme;
        let state = self.state(&text, paint.size, theme);
        theme.look.slider(paint, &state);
    }

    fn measure(&self, _fonts: &mut Fonts, theme: &Theme, width: Option<f64>) -> Size {
        let line = line_height(theme);
        let readout = if self.has_readout {
            text_height(&theme.text) * 0.8
        } else {
            0.0
        };
        let knob = (line * 1.7).max(KNOB);
        match self.shape {
            SliderShape::Knob => Size::new(knob + 10.0, knob + readout),
            SliderShape::Horizontal => Size::new(width.unwrap_or(180.0), line),
            SliderShape::Vertical => Size::new(44.0, 160.0),
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Frame(_) => {
                if self.shown != self.value.position() {
                    context.repaint();
                }
                true
            }
            Event::Down(pointer) => self.down(pointer, context),
            Event::Drag(pointer) => {
                self.drag(pointer, context);
                true
            }
            Event::Up(pointer) => {
                let held = self.held.as_ref();
                if held.is_some_and(|held| held.pointer == pointer.id) {
                    self.release();
                }
                true
            }
            Event::Cancel => {
                self.release();
                true
            }
            Event::Wheel(wheel) => self.wheel(wheel, context),
            Event::KeyDown(press) => self.key(press, context),
            _ => false,
        }
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let position = self.value.position();
        let shown = Description::new(Role::Slider, self.value.name());
        let step = self.value.steps();
        Some(shown.value(self.value.text(position)).number(AccessNumber {
            value: position,
            min: 0.0,
            max: 1.0,
            step: Some(step.map_or(KEY_STEP, |steps| 1.0 / f64::from(steps.max(1)))),
        }))
    }

    fn act(
        &mut self,
        _part: Option<u32>,
        action: &AccessAction,
        context: &mut Context<'_>,
    ) -> bool {
        let step = self.value.steps();
        let step = step.map_or(KEY_STEP, |steps| 1.0 / f64::from(steps.max(1)));
        let position = match action {
            AccessAction::Increase => self.value.position() + step,
            AccessAction::Decrease => self.value.position() - step,
            AccessAction::SetNumber(position) => *position,
            AccessAction::SetText(text) => match self.value.parse(text) {
                Some(position) => position,
                None => return false,
            },
            _ => return false,
        };
        self.jump(position, context);
        true
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn cursor(&self, _point: Point) -> CursorIcon {
        match self.shape {
            SliderShape::Horizontal => CursorIcon::EwResize,
            SliderShape::Knob | SliderShape::Vertical => CursorIcon::NsResize,
        }
    }
}

impl Drop for Slider {
    fn drop(&mut self) {
        self.release();
    }
}
