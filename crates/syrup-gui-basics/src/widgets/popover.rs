use std::rc::Rc;

use syrup_graphics::geometry::{Point, Rect, Size};

use super::menu::find_place;
use crate::{
    Component, ComponentId, Context, Description, Event, Handle, Key, NamedKey, Paint, Role, Theme,
    Tree,
};

const MARGIN: f64 = 8.0;
const GAP: f64 = 4.0;

type Build = dyn FnOnce(&mut Context<'_>) -> ComponentId;

/// A small window in front of everything, next to what opened it. It closes after a click outside
/// or Escape.
pub struct Popover {
    build: Option<Box<Build>>,
    content: Option<ComponentId>,
    anchor: Rect,
    wanted: Size,
    area: Rect,
    old_focus: Option<ComponentId>,
}

impl std::fmt::Debug for Popover {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Popover")
            .field("area", &self.area)
            .finish_non_exhaustive()
    }
}

impl Popover {
    /// Opens next to an area of the window, or in a window of its own if there is no room for it.
    pub fn open<T: Component>(
        tree: &mut Tree,
        content: T,
        anchor: Rect,
        size: Size,
        theme: Rc<Theme>,
    ) -> Handle<Self> {
        let popover = Self {
            build: Some(Box::new(|context| context.add(content).id())),
            content: None,
            anchor,
            wanted: size,
            area: Rect::ZERO,
            old_focus: tree.focus(),
        };
        let popover = tree.add_overlay(popover, theme);
        if !cfg!(any(target_os = "android", target_os = "ios")) {
            tree.move_focus(true);
        }
        popover
    }

    /// Closes it and gives the keyboard back to what had it before.
    pub fn close(&mut self, context: &mut Context<'_>) {
        context.tree.remove(context.id());
        context.tree.set_focus(self.old_focus.take());
    }
}

impl Component for Popover {
    fn attached(&mut self, context: &mut Context<'_>) {
        self.content = self.build.take().map(|build| build(context));
        context.focus();
    }

    fn layout(&mut self, context: &mut Context<'_>) {
        let anchor = self.anchor.inset((0.0, GAP));
        let (area, is_popup) = find_place(context, self.wanted, anchor, false);
        self.area = area;
        let popups = if is_popup { vec![area] } else { Vec::new() };
        context.tree.set_popups(context.id(), popups);
        if let Some(content) = self.content {
            context.tree.set_bounds(content, self.area.inset(-MARGIN));
        }
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        paint.theme.look.popup(paint, self.area);
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        let is_outside = |at: Point| !self.area.contains(at);
        match event {
            Event::Down(pointer) if is_outside(pointer.position) => self.close(context),
            Event::KeyDown(press) if press.key == Key::Named(NamedKey::Escape) => {
                self.close(context);
            }
            Event::KeyDown(_) | Event::KeyUp(_) | Event::Text(_) => return false,
            _ => {}
        }
        true
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Dialog, ""))
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}
