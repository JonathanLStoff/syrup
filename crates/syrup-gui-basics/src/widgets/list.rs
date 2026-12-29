use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use syrup_graphics::Fonts;
use syrup_graphics::geometry::{Point, Rect, Size};

use super::line_height;
use super::scroll::{Bar, Finger, wheel_delta};
use crate::tree::SLOP;
use crate::{
    AccessAction, Component, ComponentId, Context, Description, Event, Key, KeyPress, Modifiers,
    NamedKey, Paint, Pointer, PointerButton, PointerKind, Role, Theme,
};

/// One row, for drawing.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub index: usize,
    pub area: Rect,
    pub is_selected: bool,
    pub is_hovered: bool,
    /// Whether the keyboard starts from here.
    pub is_current: bool,
}

/// The selected rows of a [`List`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub rows: BTreeSet<usize>,
    /// The row that the keyboard starts from.
    pub current: Option<usize>,
    /// The other end of a range.
    pub anchor: Option<usize>,
}

impl Selection {
    pub fn one(row: usize) -> Self {
        Self {
            rows: BTreeSet::from([row]),
            current: Some(row),
            anchor: Some(row),
        }
    }
}

/// What a [`List`] shows. Only the rows in view are asked for.
pub trait Rows: 'static {
    fn count(&self) -> usize;

    fn paint(&mut self, row: &Row, paint: &mut Paint<'_>);

    /// The height of each row. By default it is one line of text.
    fn height(&self, theme: &Theme) -> f64 {
        line_height(theme)
    }

    /// What the whole list is for screen readers.
    fn role(&self) -> Role {
        Role::List
    }

    /// Describes a row to screen readers.
    fn describe(&self, index: usize) -> Description {
        Description::new(Role::ListItem, (index + 1).to_string())
    }

    /// Shows or hides the rows below a row.
    fn set_open(&mut self, index: usize, is_open: bool, selection: &mut Selection) {
        let _ = (index, is_open, selection);
    }

    /// Adds a component for a row, for example one with buttons. The list places it, and removes
    /// it when the row is out of view.
    fn build(&mut self, index: usize, context: &mut Context<'_>) -> Option<ComponentId> {
        let _ = (index, context);
        None
    }

    /// Runs after the user selected other rows.
    fn selected(&mut self, selection: &Selection, context: &mut Context<'_>) {
        let _ = (selection, context);
    }

    /// Runs after a double click or Enter.
    fn opened(&mut self, index: usize, context: &mut Context<'_>) {
        let _ = (index, context);
    }

    /// Takes a click before the list does. `at` counts from the corner of the row.
    fn clicked(
        &mut self,
        index: usize,
        at: Point,
        selection: &mut Selection,
        context: &mut Context<'_>,
    ) -> bool {
        let _ = (index, at, selection, context);
        false
    }

    /// Takes a key before the list does.
    fn key(
        &mut self,
        press: &KeyPress,
        selection: &mut Selection,
        context: &mut Context<'_>,
    ) -> bool {
        let _ = (press, selection, context);
        false
    }
}

/// Rows below each other that scroll and can be selected.
pub struct List<R> {
    pub rows: R,
    selection: Selection,
    selects_many: bool,
    bar: Bar,
    height: f64,
    hovered: Option<usize>,
    built: BTreeMap<usize, ComponentId>,
    finger: Finger,
    /// Where a finger went down that did not scroll yet.
    tapped: Option<Point>,
}

impl<R> std::fmt::Debug for List<R> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("List")
            .field("selection", &self.selection)
            .finish_non_exhaustive()
    }
}

impl<R: Rows> List<R> {
    pub fn new(rows: R) -> Self {
        Self {
            rows,
            selection: Selection::default(),
            selects_many: false,
            bar: Bar::new(true),
            height: 1.0,
            hovered: None,
            built: BTreeMap::new(),
            finger: Finger::default(),
            tapped: None,
        }
    }

    /// Lets the user select several rows with Shift and with Ctrl or Command.
    pub fn select_many(mut self) -> Self {
        self.selects_many = true;
        self
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Selects rows without calling [`Rows::selected`].
    pub fn select(&mut self, selection: Selection, context: &mut Context<'_>) {
        self.selection = selection;
        self.show_current(context);
    }

    /// Call this after the rows changed. It keeps the selection where the rows still exist.
    pub fn changed(&mut self, context: &mut Context<'_>) {
        let _ = self.selection.rows.split_off(&self.rows.count());
        for (_, component) in std::mem::take(&mut self.built) {
            context.tree.remove(component);
        }
        self.update(context);
    }

    pub(super) fn update(&mut self, context: &mut Context<'_>) {
        let theme = context.theme();
        self.height = self.rows.height(&theme).max(1.0);
        let content = self.height * self.rows.count() as f64;
        self.bar.set_sizes(content, context.size().height);
        self.build_visible(context);
        context.repaint();
    }

    fn visible(&self, height: f64) -> std::ops::Range<usize> {
        let first = (self.bar.offset() / self.height).floor() as usize;
        let last = ((self.bar.offset() + height) / self.height).ceil() as usize;
        let count = self.rows.count();
        first.min(count)..last.min(count)
    }

    fn row_area(&self, index: usize, width: f64) -> Rect {
        let top = index as f64 * self.height - self.bar.offset();
        Rect::new(0.0, top, width, top + self.height)
    }

    fn build_visible(&mut self, context: &mut Context<'_>) {
        let size = context.size();
        let visible = self.visible(size.height);
        self.built.retain(|index, component| {
            let is_kept = visible.contains(index);
            if !is_kept {
                context.tree.remove(*component);
            }
            is_kept
        });
        for index in visible {
            let built = self.built.get(&index).copied();
            let Some(component) = built.or_else(|| self.rows.build(index, context)) else {
                continue;
            };
            self.built.insert(index, component);
            let area = self.row_area(index, size.width);
            context.tree.set_bounds(component, area);
        }
    }

    fn row_at(&self, point: Point) -> Option<usize> {
        let index = ((point.y + self.bar.offset()) / self.height).floor();
        (index >= 0.0 && index < self.rows.count() as f64).then_some(index as usize)
    }

    fn moved(&mut self, has_moved: bool, context: &mut Context<'_>) {
        if has_moved {
            self.build_visible(context);
            context.repaint();
        }
    }

    fn show_current(&mut self, context: &mut Context<'_>) {
        if let Some(current) = self.selection.current {
            let top = current as f64 * self.height;
            let has_moved = self.bar.reveal(top, top + self.height);
            self.moved(has_moved, context);
        }
        context.repaint();
    }

    /// Selects nothing and shows all rows again.
    pub(super) fn clear(&mut self, context: &mut Context<'_>) {
        self.change(Selection::default(), context);
        self.changed(context);
    }

    fn change(&mut self, selection: Selection, context: &mut Context<'_>) {
        let has_changed = self.selection.rows != selection.rows;
        self.selection = selection;
        self.show_current(context);
        if has_changed {
            self.rows.selected(&self.selection, context);
        }
    }

    fn pick(&mut self, index: usize, modifiers: Modifiers, context: &mut Context<'_>) {
        let command = if cfg!(target_vendor = "apple") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        let mut selection = self.selection.clone();
        if self.selects_many && modifiers.contains(Modifiers::SHIFT) {
            let anchor = selection.anchor.unwrap_or(index);
            selection.rows = (anchor.min(index)..=anchor.max(index)).collect();
            selection.current = Some(index);
        } else if self.selects_many && modifiers.contains(command) {
            if !selection.rows.remove(&index) {
                selection.rows.insert(index);
            }
            selection.current = Some(index);
            selection.anchor = Some(index);
        } else {
            selection = Selection::one(index);
        }
        self.change(selection, context);
    }

    fn click(&mut self, pointer: &Pointer, context: &mut Context<'_>) {
        let Some(index) = self.row_at(pointer.position) else {
            self.change(Selection::default(), context);
            return;
        };
        let corner = self.row_area(index, context.size().width).origin();
        let at = pointer.position - corner.to_vec2();
        if pointer.button == PointerButton::Left {
            let is_taken = self.rows.clicked(index, at, &mut self.selection, context);
            if is_taken {
                self.update(context);
                return;
            }
        }
        if pointer.button == PointerButton::Left || !self.selection.rows.contains(&index) {
            self.pick(index, pointer.modifiers, context);
        }
        if pointer.button == PointerButton::Left && pointer.clicks == 2 {
            self.rows.opened(index, context);
        }
    }

    fn press(&mut self, press: &KeyPress, context: &mut Context<'_>) -> bool {
        if self.rows.key(press, &mut self.selection, context) {
            self.update(context);
            self.show_current(context);
            return true;
        }
        let count = self.rows.count();
        if self.selects_many
            && press.has_command()
            && matches!(&press.key, Key::Character(key) if key.eq_ignore_ascii_case("a"))
        {
            let mut selection = self.selection.clone();
            selection.rows = (0..count).collect();
            self.change(selection, context);
            return true;
        }
        let others = Modifiers::ALT | Modifiers::CONTROL | Modifiers::META;
        let Key::Named(key) = press.key else {
            return false;
        };
        if count == 0 || press.modifiers.intersects(others) {
            return false;
        }
        let page = ((context.size().height / self.height) as usize).max(2) - 1;
        let current = self.selection.current;
        let index = match key {
            NamedKey::ArrowDown => current.map_or(0, |index| index + 1),
            NamedKey::ArrowUp => current.map_or(0, |index| index.saturating_sub(1)),
            NamedKey::PageDown => current.map_or(0, |index| index + page),
            NamedKey::PageUp => current.map_or(0, |index| index.saturating_sub(page)),
            NamedKey::Home => 0,
            NamedKey::End => count - 1,
            NamedKey::Enter => {
                if let Some(current) = current.filter(|index| *index < count) {
                    self.rows.opened(current, context);
                }
                return current.is_some();
            }
            _ => return false,
        };
        self.pick(index.min(count - 1), press.modifiers, context);
        true
    }

    fn hover(&mut self, row: Option<usize>, context: &mut Context<'_>) {
        if self.hovered != row {
            self.hovered = row;
            context.repaint();
        }
    }

    fn down(&mut self, pointer: &Pointer, area: Rect, context: &mut Context<'_>) -> bool {
        if pointer.kind == PointerKind::Touch {
            let is_gliding = self.finger.glide(Duration::ZERO).is_some();
            self.tapped = (!is_gliding).then_some(pointer.position);
            self.finger.down(pointer.position);
            context.set_animated(false);
        } else if self.bar.grab(pointer.position, area) {
            self.moved(true, context);
        } else {
            self.click(pointer, context);
        }
        true
    }

    fn drag(&mut self, pointer: &Pointer, area: Rect, context: &mut Context<'_>) {
        let has_moved = if self.finger.is_down() {
            let at = pointer.position;
            if self
                .tapped
                .is_some_and(|from| (at.y - from.y).abs() <= SLOP)
            {
                return;
            }
            self.tapped = None;
            let moved = self.finger.moved(at);
            self.bar.scroll_to(self.bar.offset() - moved.y)
        } else {
            self.bar.drag(pointer.position, area)
        };
        self.moved(has_moved, context);
    }
}

impl<R: Rows> Component for List<R> {
    fn layout(&mut self, context: &mut Context<'_>) {
        self.update(context);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        for index in self.visible(paint.size.height) {
            let row = Row {
                index,
                area: self.row_area(index, paint.size.width),
                is_selected: self.selection.rows.contains(&index),
                is_hovered: self.hovered == Some(index),
                is_current: self.selection.current == Some(index),
            };
            theme.look.row(paint, &row);
            self.rows.paint(&row, paint);
        }
    }

    fn paint_over(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        if !theme.is_touch || self.finger.is_moving() {
            self.bar.paint(paint, paint.bounds());
        }
        theme.look.focus(paint, paint.bounds());
    }

    fn measure(&self, _fonts: &mut Fonts, theme: &Theme, width: Option<f64>) -> Size {
        let height = self.rows.height(theme) * self.rows.count().clamp(1, 8) as f64;
        Size::new(width.unwrap_or(200.0), height)
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        let area = context.size().to_rect();
        match event {
            Event::Move(pointer) => {
                self.hover(self.row_at(pointer.position), context);
                true
            }
            Event::Leave => {
                self.hover(None, context);
                true
            }
            Event::Down(pointer) => self.down(pointer, area, context),
            Event::Drag(pointer) => {
                self.drag(pointer, area, context);
                true
            }
            Event::Up(pointer) => {
                self.bar.release();
                if self.finger.is_down() {
                    let is_moving = self.finger.up();
                    if self.tapped.take().is_some() {
                        self.finger.stop();
                        self.click(pointer, context);
                    } else {
                        context.set_animated(is_moving);
                    }
                }
                context.repaint();
                true
            }
            Event::Cancel => {
                self.bar.release();
                self.finger.stop();
                self.tapped = None;
                true
            }
            Event::Frame(elapsed) => {
                let before = self.bar.offset();
                if let Some(moved) = self.finger.glide(*elapsed) {
                    let has_moved = self.bar.scroll_to(before - moved.y);
                    self.moved(has_moved, context);
                }
                if *elapsed > Duration::ZERO && self.bar.offset() == before {
                    self.finger.stop();
                    context.set_animated(false);
                    context.repaint();
                }
                true
            }
            Event::Wheel(wheel) => {
                let offset = self.bar.offset() - wheel_delta(wheel).y;
                let has_moved = self.bar.scroll_to(offset);
                self.moved(has_moved, context);
                self.hover(self.row_at(wheel.position), context);
                has_moved
            }
            Event::KeyDown(press) => self.press(press, context),
            _ => false,
        }
    }

    fn describe(&self, size: Size, _theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(self.rows.role(), "");
        let count = self.rows.count();
        for index in self.visible(size.height) {
            let mut row = self.rows.describe(index);
            row.is_selected = Some(self.selection.rows.contains(&index));
            row.place = Some((index, count));
            let area = self.row_area(index, size.width);
            shown = shown.part(index as u32, area, row);
        }
        shown.focus = self.selection.current.map(|current| current as u32);
        Some(shown)
    }

    fn act(&mut self, part: Option<u32>, action: &AccessAction, context: &mut Context<'_>) -> bool {
        let index = part.map(|part| part as usize);
        let Some(index) = index.filter(|index| *index < self.rows.count()) else {
            return false;
        };
        match action {
            AccessAction::Press if self.selection.rows.contains(&index) => {
                self.rows.opened(index, context);
            }
            AccessAction::Press => self.pick(index, Modifiers::empty(), context),
            AccessAction::Reveal => {
                let top = index as f64 * self.height;
                let has_moved = self.bar.reveal(top, top + self.height);
                self.moved(has_moved, context);
            }
            AccessAction::Open | AccessAction::Close => {
                let is_open = *action == AccessAction::Open;
                self.rows.set_open(index, is_open, &mut self.selection);
                self.update(context);
            }
            _ => return false,
        }
        true
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn covers(&self, point: Point, size: Size) -> bool {
        self.bar.is_over(point, size.to_rect())
    }
}
