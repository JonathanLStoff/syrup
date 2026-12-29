use std::rc::Rc;
use std::time::Duration;

use syrup_graphics::geometry::{Point, Rect, Size};

use super::{is_enter, line_height, text_size};
use crate::{
    AccessAction, Component, ComponentId, Context, Description, Event, Handle, Key, MenuLine,
    NamedKey, Paint, Role, Shortcut, Theme, Tree,
};

const MARGIN: f64 = 4.0;
const SEPARATOR: f64 = 9.0;
/// How long the mouse rests on a line before its submenu opens, or before another one closes. It
/// leaves time to cross other lines on the way to a submenu.
const DELAY: Duration = Duration::from_millis(180);

/// The number of a line for screen readers has its list above these bits.
const LINE_BITS: u32 = 24;

fn part_id(level: usize, line: usize) -> u32 {
    ((level as u32) << LINE_BITS) | line as u32
}

type Pick = Box<dyn FnOnce(&mut Tree)>;
type Build = Box<dyn FnOnce(&mut Context<'_>) -> ComponentId>;

pub(crate) enum Kind {
    Line,
    Separator,
    Heading,
    Submenu(Vec<MenuItem>),
    Waiting(Build),
    Component(ComponentId),
}

/// One line of a [`Menu`].
pub struct MenuItem {
    pub(crate) text: String,
    pub(crate) kind: Kind,
    pub(crate) shortcut: Option<Shortcut>,
    pub(crate) is_chosen: bool,
    pub(crate) is_enabled: bool,
    pub(crate) pick: Option<Pick>,
}

impl std::fmt::Debug for MenuItem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MenuItem")
            .field("text", &self.text)
            .field("is_chosen", &self.is_chosen)
            .field("is_enabled", &self.is_enabled)
            .finish_non_exhaustive()
    }
}

impl MenuItem {
    fn of(kind: Kind, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind,
            shortcut: None,
            is_chosen: false,
            is_enabled: true,
            pick: None,
        }
    }

    pub fn new(text: impl Into<String>) -> Self {
        Self::of(Kind::Line, text)
    }

    /// A thin line between groups.
    pub fn separator() -> Self {
        Self::of(Kind::Separator, "")
    }

    /// A title above a group.
    pub fn heading(text: impl Into<String>) -> Self {
        Self::of(Kind::Heading, text)
    }

    /// A line that opens another menu next to it.
    pub fn submenu(text: impl Into<String>, items: Vec<Self>) -> Self {
        Self::of(Kind::Submenu(items), text)
    }

    /// Any component in the place of a line, such as a slider. The menu stays open while it is
    /// used. The native menu bars of Windows and macOS leave it out.
    pub fn component(component: impl Component) -> Self {
        let build = |context: &mut Context<'_>| context.add(component).id();
        Self::of(Kind::Waiting(Box::new(build)), "")
    }

    /// Runs when the user chooses the line, after the menu closed.
    pub fn on_pick(mut self, pick: impl FnOnce(&mut Tree) + 'static) -> Self {
        self.pick = Some(Box::new(pick));
        self
    }

    /// Shows a check mark.
    pub fn chosen(mut self, is_chosen: bool) -> Self {
        self.is_chosen = is_chosen;
        self
    }

    pub fn enabled(mut self, is_enabled: bool) -> Self {
        self.is_enabled = is_enabled;
        self
    }

    /// Shows the keys that do the same. They work for the menus of a [`crate::MenuBar`], and while
    /// the menu is open.
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    fn can_be_chosen(&self) -> bool {
        self.is_enabled && matches!(self.kind, Kind::Line | Kind::Submenu(_))
    }

    /// The action of the line with this shortcut, here or further inside.
    pub(crate) fn take_action(items: &mut [Self], press: &crate::KeyPress) -> Option<Pick> {
        items.iter_mut().find_map(|item| match &mut item.kind {
            _ if !item.is_enabled => None,
            Kind::Submenu(items) => Self::take_action(items, press),
            _ if item.shortcut.as_ref()?.matches(press) => item.pick.take(),
            _ => None,
        })
    }
}

/// One of the open lists. The first one is the menu itself.
struct Level {
    /// The line of the list before that opened this one.
    parent: usize,
    /// Where each line starts, and where the last one ends.
    tops: Vec<f64>,
    width: f64,
    area: Rect,
    scrolled: f64,
    highlighted: Option<usize>,
}

/// What the user does beside an open menu, for a menu bar.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Beside {
    Move(Point),
    Next,
    Previous,
    Closed,
}

type Around = Rc<dyn Fn(Beside, &mut Tree)>;

/// A list of choices in front of everything. It closes after a choice, a click outside, or Escape.
///
/// It opens in a window of its own where the window of the interface has no room for it.
pub struct Menu {
    items: Vec<MenuItem>,
    levels: Vec<Level>,
    anchor: Rect,
    old_focus: Option<ComponentId>,
    /// The list to look at again once the mouse rested.
    waiting: Option<(usize, Duration)>,
    starts_at_choice: bool,
    pub(crate) around: Option<Around>,
}

impl std::fmt::Debug for Menu {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Menu")
            .field("items", &self.items)
            .finish_non_exhaustive()
    }
}

/// Finds a place next to an area, below or above it, or at its sides. The result can be smaller
/// than `size`, and then the second value is `false`.
pub(super) fn beside(size: Size, anchor: Rect, is_at_side: bool, room: Rect) -> (Rect, bool) {
    let width = size.width.min(room.width());
    if is_at_side {
        let fits_right = anchor.x1 + width <= room.x1;
        let fits_left = anchor.x0 - width >= room.x0;
        let left = if fits_right || !fits_left {
            anchor.x1.min(room.x1 - width)
        } else {
            anchor.x0 - width
        };
        let height = size.height.min(room.height());
        let top = anchor.y0.min(room.y1 - height).max(room.y0);
        let area = Rect::from_origin_size((left, top), (width, height));
        return (area, (fits_right || fits_left) && area.size() == size);
    }
    let below = room.y1 - anchor.y1;
    let above = anchor.y0 - room.y0;
    let is_above = size.height > below && above > below;
    let height = size.height.min(if is_above { above } else { below });
    let height = height.max(0.0);
    let top = if is_above {
        anchor.y0 - height
    } else {
        anchor.y1
    };
    let left = anchor.x0.min(room.x1 - width).max(room.x0);
    let area = Rect::from_origin_size((left, top), (width, height));
    (area, area.size() == size)
}

/// Like [`beside`], in the window if there is room and else on the whole screen. The second value
/// tells whether it needs a window of its own.
pub(super) fn find_place(
    context: &Context<'_>,
    size: Size,
    anchor: Rect,
    is_at_side: bool,
) -> (Rect, bool) {
    let (area, fits) = beside(size, anchor, is_at_side, context.size().to_rect());
    if fits {
        return (area, false);
    }
    context.tree.popup_space().map_or((area, false), |space| {
        (beside(size, anchor, is_at_side, space).0, true)
    })
}

impl Menu {
    /// Opens a menu next to an area of the window.
    pub fn open(
        tree: &mut Tree,
        items: Vec<MenuItem>,
        anchor: Rect,
        theme: Rc<Theme>,
    ) -> Handle<Self> {
        let menu = Self {
            items,
            levels: Vec::new(),
            anchor,
            old_focus: tree.focus(),
            waiting: None,
            starts_at_choice: false,
            around: None,
        };
        let menu = tree.add_overlay(menu, theme);
        tree.set_focus(Some(menu.id()));
        menu
    }

    /// Starts at the line with the check mark, as in a list of choices.
    pub fn start_at_choice(&mut self, context: &mut Context<'_>) {
        self.starts_at_choice = true;
        if !self.levels.is_empty() {
            self.highlight_choice(context);
        }
    }

    fn highlight_choice(&mut self, context: &mut Context<'_>) {
        let chosen = self.items.iter().position(|item| item.is_chosen);
        self.highlight(0, chosen, context);
        self.show_highlighted(0, context);
    }

    /// Closes the menu without a choice.
    pub fn close(&mut self, context: &mut Context<'_>) {
        self.leave(context);
        if let Some(around) = self.around.take() {
            around(Beside::Closed, context.tree);
        }
    }

    fn leave(&mut self, context: &mut Context<'_>) {
        let had_focus = self.has_focus(context);
        context.tree.remove(context.id);
        if had_focus {
            context.tree.set_focus(self.old_focus);
        }
    }

    fn has_focus(&self, context: &Context<'_>) -> bool {
        let focus = context.tree.focus();
        let mut path = std::iter::successors(focus, |id| context.tree.parent(*id));
        path.any(|id| id == context.id)
    }

    fn items(&self, level: usize) -> &[MenuItem] {
        let parents = self.levels[..=level].iter().skip(1);
        parents.fold(&self.items, |items, level| {
            match &items[level.parent].kind {
                Kind::Submenu(items) => items,
                _ => &[],
            }
        })
    }

    fn items_mut(&mut self, level: usize) -> &mut [MenuItem] {
        let parents = self.levels[..=level].iter().skip(1);
        parents.fold(&mut self.items, |items, level| {
            match &mut items[level.parent].kind {
                Kind::Submenu(items) => items,
                _ => &mut [],
            }
        })
    }

    /// Opens the list of a line, or the first one.
    fn add_level(&mut self, parent: usize, context: &mut Context<'_>) {
        let level = self.levels.len();
        self.levels.push(Level {
            parent,
            tops: vec![0.0],
            width: 0.0,
            area: Rect::ZERO,
            scrolled: 0.0,
            highlighted: None,
        });
        let theme = context.theme();
        let line = line_height(&theme.text);
        let (mut tops, mut width) = (vec![0.0], 0.0f64);
        let mut bottom = 0.0;
        for item in self.items_mut(level) {
            if let Kind::Waiting(_) = item.kind
                && let Kind::Waiting(build) = std::mem::replace(&mut item.kind, Kind::Line)
            {
                item.kind = Kind::Component(build(context));
            }
            let size = match item.kind {
                Kind::Separator => Size::new(0.0, SEPARATOR),
                Kind::Component(id) => {
                    context.tree.set_visible(id, true);
                    context.tree.measure(id, None) + Size::new(2.0 * MARGIN, 0.0)
                }
                _ => {
                    let fonts = context.tree.fonts();
                    let mut width = text_size(fonts, &item.text, &theme.text).width;
                    if let Some(shortcut) = &item.shortcut {
                        let text = shortcut.to_string();
                        width += 24.0 + text_size(fonts, &text, &theme.text).width;
                    }
                    if matches!(item.kind, Kind::Submenu(_)) {
                        width += 16.0;
                    }
                    Size::new(width + 40.0, line)
                }
            };
            width = width.max(size.width);
            bottom += size.height;
            tops.push(bottom);
        }
        let new = &mut self.levels[level];
        new.tops = tops;
        new.width = width;
        self.arrange(context);
        context.repaint();
    }

    /// Closes all lists after the first `count`.
    fn keep_levels(&mut self, count: usize, context: &mut Context<'_>) {
        if count >= self.levels.len() {
            return;
        }
        for level in count..self.levels.len() {
            for item in self.items(level) {
                if let Kind::Component(id) = item.kind {
                    context.tree.set_visible(id, false);
                }
            }
        }
        self.levels.truncate(count);
        self.arrange(context);
        context.repaint();
    }

    /// Finds the places of all open lists.
    fn arrange(&mut self, context: &mut Context<'_>) {
        let mut popups = Vec::new();
        for index in 0..self.levels.len() {
            let is_first = index == 0;
            let anchor = if is_first {
                self.anchor
            } else {
                let line = self.line_area(index - 1, self.levels[index].parent);
                line + Point::new(0.0, -MARGIN).to_vec2()
            };
            let level = &mut self.levels[index];
            let least = if is_first { anchor.width() } else { 0.0 };
            let height = level.tops.last().copied().unwrap_or_default();
            let size = Size::new(level.width.max(least), height + 2.0 * MARGIN);
            let (area, is_popup) = find_place(context, size, anchor, !is_first);
            level.area = area;
            if is_popup {
                popups.push(area);
            }
            self.scroll(index, self.levels[index].scrolled, context);
        }
        context.tree.set_popups(context.id, popups);
        if let Some(last) = self.levels.len().checked_sub(1) {
            self.show_highlighted(last, context);
        }
    }

    fn line_area(&self, level: usize, index: usize) -> Rect {
        let level = &self.levels[level];
        let top = level.area.y0 + MARGIN - level.scrolled;
        let (left, right) = (level.area.x0 + MARGIN, level.area.x1 - MARGIN);
        Rect::new(
            left,
            top + level.tops[index],
            right,
            top + level.tops[index + 1],
        )
    }

    /// The list at a point, and its line there.
    fn line_at(&self, point: Point) -> Option<(usize, Option<usize>)> {
        let mut levels = self.levels.iter().enumerate().rev();
        let (index, level) = levels.find(|(_, level)| level.area.contains(point))?;
        let at = point.y - level.area.y0 - MARGIN + level.scrolled;
        let line = level.tops.windows(2).position(|ends| {
            let [top, bottom] = [ends[0], ends[1]];
            (top..bottom).contains(&at)
        });
        Some((index, line))
    }

    fn highlight(&mut self, level: usize, line: Option<usize>, context: &mut Context<'_>) {
        let line = line.filter(|line| self.items(level)[*line].can_be_chosen());
        if self.levels[level].highlighted != line {
            self.levels[level].highlighted = line;
            context.repaint();
        }
    }

    fn scroll(&mut self, level: usize, to: f64, context: &mut Context<'_>) {
        let list = &mut self.levels[level];
        let height = list.tops.last().copied().unwrap_or_default() + 2.0 * MARGIN;
        let to = to.clamp(0.0, (height - list.area.height()).max(0.0));
        if list.scrolled != to {
            list.scrolled = to;
            context.repaint();
        }
        let inner = self.levels[level].area.inset((0.0, -MARGIN));
        for index in 0..self.items(level).len() {
            if let Kind::Component(id) = self.items(level)[index].kind {
                let area = self.line_area(level, index);
                let is_shown = area.y0 >= inner.y0 - 0.5 && area.y1 <= inner.y1 + 0.5;
                context.tree.set_bounds(id, area);
                context.tree.set_visible(id, is_shown);
            }
        }
    }

    fn show_highlighted(&mut self, level: usize, context: &mut Context<'_>) {
        let list = &self.levels[level];
        if let Some(index) = list.highlighted {
            let line = self.line_area(level, index);
            let above = (list.area.y0 + MARGIN - line.y0).max(0.0);
            let below = (line.y1 - list.area.y1 + MARGIN).max(0.0);
            self.scroll(level, list.scrolled - above + below, context);
        }
    }

    /// Moves the highlight to the next line that can be chosen and that `is_wanted`.
    fn walk(
        &mut self,
        start: Option<usize>,
        is_down: bool,
        is_wanted: impl Fn(&MenuItem) -> bool,
        context: &mut Context<'_>,
    ) {
        let level = self.levels.len() - 1;
        let mut order: Vec<_> = (0..self.items(level).len()).collect();
        if !is_down {
            order.reverse();
        }
        let start = start.and_then(|start| order.iter().position(|index| *index == start));
        order.rotate_left(start.map_or(0, |start| start + 1));
        let items = self.items(level);
        let next = order
            .into_iter()
            .find(|index| items[*index].can_be_chosen() && is_wanted(&items[*index]));
        if next.is_some() {
            self.highlight(level, next, context);
            self.show_highlighted(level, context);
        }
    }

    /// Opens the list of the highlighted line and closes those after it.
    fn follow(&mut self, level: usize, context: &mut Context<'_>) -> bool {
        self.waiting = None;
        let line = self.levels[level].highlighted;
        let line = line.filter(|line| {
            let kind = &self.items(level)[*line].kind;
            matches!(kind, Kind::Submenu(_))
        });
        let open = self.levels.get(level + 1).map(|level| level.parent);
        if line != open {
            self.keep_levels(level + 1, context);
            if let Some(line) = line {
                self.add_level(line, context);
            }
        }
        line.is_some()
    }

    fn pick(&mut self, level: usize, line: usize, context: &mut Context<'_>) {
        if !self.items(level)[line].can_be_chosen() {
            return;
        }
        self.highlight(level, Some(line), context);
        if self.follow(level, context) {
            return;
        }
        let pick = self.items_mut(level)[line].pick.take();
        self.close(context);
        if let Some(pick) = pick {
            pick(context.tree);
        }
    }

    fn pointer_moved(&mut self, point: Point, context: &mut Context<'_>) {
        let Some((level, line)) = self.line_at(point) else {
            if let Some(around) = self.around.clone() {
                around(Beside::Move(point), context.tree);
            }
            return;
        };
        for index in 0..level {
            let parent = self.levels[index + 1].parent;
            self.highlight(index, Some(parent), context);
        }
        self.highlight(level, line, context);
        let highlighted = self.levels[level].highlighted;
        let wanted = highlighted.filter(|line| {
            let kind = &self.items(level)[*line].kind;
            matches!(kind, Kind::Submenu(_))
        });
        let open = self.levels.get(level + 1).map(|level| level.parent);
        if wanted == open || line.is_none() {
            self.waiting = None;
        } else if self.waiting.is_none_or(|(waiting, _)| waiting != level) {
            self.waiting = Some((level, DELAY));
        }
    }

    fn key(&mut self, press: &crate::KeyPress, context: &mut Context<'_>) {
        let level = self.levels.len() - 1;
        let highlighted = self.levels[level].highlighted;
        match &press.key {
            Key::Named(NamedKey::Tab) => self.close(context),
            Key::Named(NamedKey::Escape) if level == 0 => self.close(context),
            Key::Named(NamedKey::Escape) => self.keep_levels(level, context),
            Key::Named(NamedKey::ArrowDown) => self.walk(highlighted, true, |_| true, context),
            Key::Named(NamedKey::ArrowUp) => self.walk(highlighted, false, |_| true, context),
            Key::Named(NamedKey::Home) => self.walk(None, true, |_| true, context),
            Key::Named(NamedKey::End) => self.walk(None, false, |_| true, context),
            Key::Named(NamedKey::ArrowRight) => {
                if self.follow(level, context) {
                    self.walk(None, true, |_| true, context);
                } else if let Some(around) = self.around.clone() {
                    around(Beside::Next, context.tree);
                }
            }
            Key::Named(NamedKey::ArrowLeft) => {
                if level > 0 {
                    self.keep_levels(level, context);
                } else if let Some(around) = self.around.clone() {
                    around(Beside::Previous, context.tree);
                }
            }
            _ if is_enter(press) => {
                if let Some(line) = highlighted {
                    self.pick(level, line, context);
                    if self.levels.len() > level + 1 {
                        self.walk(None, true, |_| true, context);
                    }
                }
            }
            key => {
                if Shortcut::is_possible(press) {
                    if let Some(pick) = MenuItem::take_action(&mut self.items, press) {
                        self.close(context);
                        pick(context.tree);
                    }
                } else if let Key::Character(typed) = key {
                    let typed = typed.to_lowercase();
                    let starts = |item: &MenuItem| item.text.to_lowercase().starts_with(&typed);
                    self.walk(highlighted, true, starts, context);
                }
            }
        }
    }
}

impl Component for Menu {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn layout(&mut self, context: &mut Context<'_>) {
        if self.levels.is_empty() {
            self.add_level(0, context);
            if self.starts_at_choice {
                self.highlight_choice(context);
            }
        } else {
            self.arrange(context);
        }
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        for (index, level) in self.levels.iter().enumerate() {
            theme.look.popup(paint, level.area);
            paint.graphics.save();
            let inner = level.area.inset((0.0, -MARGIN));
            paint.graphics.clip_rect(inner);
            for (line, item) in self.items(index).iter().enumerate() {
                let area = self.line_area(index, line);
                if !area.overlaps(inner) {
                    continue;
                }
                match item.kind {
                    Kind::Separator => theme.look.menu_separator(paint, area),
                    Kind::Heading => theme.look.menu_heading(paint, area, &item.text),
                    Kind::Component(_) | Kind::Waiting(_) => {}
                    Kind::Line | Kind::Submenu(_) => {
                        let shortcut = item.shortcut.as_ref().map(Shortcut::to_string);
                        let line = MenuLine {
                            area,
                            text: &item.text,
                            shortcut: shortcut.as_deref().unwrap_or_default(),
                            has_submenu: matches!(item.kind, Kind::Submenu(_)),
                            is_chosen: item.is_chosen,
                            is_highlighted: level.highlighted == Some(line),
                            is_enabled: item.is_enabled,
                        };
                        theme.look.menu_line(paint, &line);
                    }
                }
            }
            paint.graphics.restore();
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Move(pointer) | Event::Drag(pointer) => {
                self.pointer_moved(pointer.position, context);
            }
            Event::Down(pointer) => {
                if self.line_at(pointer.position).is_some() {
                    self.pointer_moved(pointer.position, context);
                } else {
                    self.close(context);
                }
            }
            Event::Up(pointer) => {
                if let Some((level, Some(line))) = self.line_at(pointer.position) {
                    self.pick(level, line, context);
                }
            }
            Event::Wheel(wheel) => {
                if let Some((level, _)) = self.line_at(wheel.position) {
                    self.keep_levels(level + 1, context);
                    let to = self.levels[level].scrolled - wheel.delta.y;
                    self.scroll(level, to, context);
                    self.pointer_moved(wheel.position, context);
                }
            }
            Event::Frame(elapsed) => {
                if !self.has_focus(context) {
                    self.close(context);
                } else if let Some((level, left)) = self.waiting {
                    let left = left.saturating_sub(*elapsed);
                    self.waiting = Some((level, left));
                    if left.is_zero() {
                        self.follow(level, context);
                    }
                }
            }
            Event::KeyDown(press) => self.key(press, context),
            Event::FocusLost if !self.has_focus(context) => self.close(context),
            _ => {}
        }
        true
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(Role::Menu, "");
        for level in 0..self.levels.len() {
            for (line, item) in self.items(level).iter().enumerate() {
                let role = match item.kind {
                    Kind::Line | Kind::Submenu(_) => Role::MenuItem,
                    Kind::Heading => Role::Label,
                    _ => continue,
                };
                let mut part = Description::new(role, item.text.as_str());
                part.value = item.shortcut.as_ref().map(ToString::to_string);
                part.is_disabled = !item.is_enabled;
                part.is_on = item.is_chosen.then_some(true);
                let open = self.levels.get(level + 1).map(|level| level.parent);
                part.is_open = matches!(item.kind, Kind::Submenu(_)).then_some(open == Some(line));
                shown = shown.part(part_id(level, line), self.line_area(level, line), part);
            }
        }
        let mut levels = self.levels.iter().enumerate().rev();
        shown.focus = levels.find_map(|(index, level)| Some(part_id(index, level.highlighted?)));
        Some(shown)
    }

    fn act(&mut self, part: Option<u32>, action: &AccessAction, context: &mut Context<'_>) -> bool {
        let Some(part) = part else {
            return false;
        };
        let level = (part >> LINE_BITS) as usize;
        let line = (part & ((1 << LINE_BITS) - 1)) as usize;
        if level >= self.levels.len() {
            return false;
        }
        let Some(item) = self.items(level).get(line) else {
            return false;
        };
        let can_be_chosen = item.can_be_chosen();
        match action {
            AccessAction::Press | AccessAction::Open if can_be_chosen => {
                self.pick(level, line, context);
            }
            AccessAction::Close => self.keep_levels(level + 1, context),
            AccessAction::Reveal if can_be_chosen => {
                self.highlight(level, Some(line), context);
                self.show_highlighted(level, context);
            }
            _ => return false,
        }
        true
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}
