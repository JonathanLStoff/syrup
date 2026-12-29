use syrup::audio_processors::{EditorLink, PresetBar};
use syrup::data_structures::{HistoryLimits, Tree, UndoManager};
use syrup::gui::graphics::geometry::{BezPath, Circle, Line as Segment, Point, Shape, Size};
use syrup::gui::graphics::{Color, Fill, Fonts};
use syrup::gui::{
    AccessAction, Align, Button, Colors, Component, ComponentId, Context, Description, Event,
    Handle, Item, Key, KeyPress, Label, Modifiers, NamedKey, Paint, Panel, Pointer, PointerButton,
    Role, ScrollView, Theme,
};

use crate::all_presets;
use crate::curve::{Curve, GAP, Line, MOST_POINTS, point, points_of};

/// Below this width, the controls stand below the curve.
const NARROW: f64 = 640.0;
/// Below this width, there is no room for everything in one row.
const MEDIUM: f64 = 820.0;
const RADIUS: f64 = 5.0;
/// How far from a point a click still takes it.
const REACH: f64 = if cfg!(any(target_os = "android", target_os = "ios")) {
    20.0
} else {
    12.0
};
const HELP: &str = if cfg!(any(target_os = "android", target_os = "ios")) {
    "Double-tap to add or remove"
} else {
    "Double-click adds or removes a point"
};
const NUDGE: f64 = 0.02;

pub(crate) const BACKGROUND: Color = Color::from_rgb8(28, 22, 18);

fn theme() -> Theme {
    let dark = Theme::dark().for_touch();
    Theme {
        colors: Colors {
            background: BACKGROUND,
            surface: Color::from_rgb8(40, 32, 26),
            control: Color::from_rgb8(78, 62, 50),
            accent: Color::from_rgb8(255, 146, 66),
            on_accent: Color::from_rgb8(28, 22, 18),
            ..dark.colors
        },
        ..dark
    }
}

pub(crate) struct Window {
    link: EditorLink,
    curve: Curve,
    content: Option<ComponentId>,
}

impl Window {
    pub(crate) fn new(link: EditorLink, curve: Curve) -> Self {
        Self {
            link,
            curve,
            content: None,
        }
    }

    fn controls(&self, title: &str, switches: &[&str], knobs: &[&str]) -> Panel {
        let row = |down| Panel::row().gaps(14.0, down).align(Align::Center);
        let mut top = row(0.0).narrow(MEDIUM, row(2.0).wrap());
        top = top.with(Label::new(title).weight(600.0), Item::new().rigid());
        for id in switches {
            top = top.with(self.link.control(id), Item::new().rigid());
        }
        let mut row = Panel::row().gap(10.0).align(Align::End);
        for id in knobs {
            row = row.with(self.link.control(id), Item::new().grow(1.0));
        }
        Panel::column()
            .gap(10.0)
            .with(top, Item::new())
            .with(row, Item::new())
    }

    fn presets(&self) -> Option<PresetBar> {
        let link = self.link.clone();
        let presets = all_presets(&self.curve, move || link.state_changed())?;
        Some(PresetBar::new(&self.link, presets))
    }
}

impl Component for Window {
    fn attached(&mut self, context: &mut Context<'_>) {
        let me = context.id();
        context.tree.set_theme(me, theme());
        let mut whole = Panel::column().padding(16.0).gap(14.0);
        if let Some(bar) = self.presets() {
            whole = whole.with(bar, Item::new().rigid());
        }
        let scroll = context.add(ScrollView::vertical(whole));
        self.content = Some(scroll.id());
        let Some(whole) = context.tree.children(scroll).first().copied() else {
            return;
        };
        let whole = Handle::<Panel>::new(whole);
        let controls = Panel::column()
            .gap(18.0)
            .with(
                self.controls("Shape", &[], &["drive", "fold", "output", "mix"]),
                Item::new().rigid(),
            )
            .with(
                self.controls("Crush", &["dither", "reduce", "filter"], &["bits", "rate"]),
                Item::new().rigid(),
            );
        let editor = CurveEditor::new(self.link.clone(), self.curve.clone());
        context.tree.update(whole, |whole, context| {
            let row = Panel::row()
                .gap(20.0)
                .narrow(NARROW, Panel::column().gap(20.0));
            let row = whole.add(row, Item::new().grow(1.0).min_size(0.0, 0.0), context);
            context.tree.update(row, |row, context| {
                let left = Panel::column().gap(8.0);
                let left = row.add(left, Item::new().grow(1.0).min_size(0.0, 190.0), context);
                row.add(
                    controls,
                    Item::new()
                        .width(370.0)
                        .rigid()
                        .narrow(NARROW, Item::new().rigid()),
                    context,
                );
                context.tree.update(left, |left, context| {
                    let editor = left.add(editor, Item::new().grow(1.0), context);
                    let bottom = Panel::row().gap(8.0).align(Align::Center);
                    let bottom = left.add(bottom, Item::new().rigid(), context);
                    context.tree.update(bottom, |bottom, context| {
                        let undo = Button::new("Undo").on_click(move |context| {
                            context
                                .tree
                                .update(editor, |it, context| it.travel(true, context));
                        });
                        let redo = Button::new("Redo").on_click(move |context| {
                            context
                                .tree
                                .update(editor, |it, context| it.travel(false, context));
                        });
                        let undo = bottom.add(undo, Item::new().rigid(), context);
                        let redo = bottom.add(redo, Item::new().rigid(), context);
                        let help = Label::new(HELP).weak();
                        bottom.add(help, Item::new().grow(1.0).min_size(0.0, 0.0), context);
                        context.tree.update(editor, |editor, context| {
                            editor.buttons = Some([undo, redo]);
                            editor.show_history(context);
                        });
                    });
                });
            });
        });
    }

    fn content(&self) -> Option<ComponentId> {
        self.content
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let area = paint.bounds();
        let color = paint.theme.colors.background;
        paint.graphics.fill_rect(area, &color.into());
    }
}

/// Edits the curve in a tree, so that every drag is one step to undo.
struct CurveEditor {
    link: EditorLink,
    curve: Curve,
    version: u64,
    tree: Tree,
    history: UndoManager,
    line: Line,
    chosen: Option<usize>,
    is_dragging: bool,
    input: f64,
    buttons: Option<[Handle<Button>; 2]>,
}

fn new_tree(curve: &Curve) -> (Tree, UndoManager) {
    let tree = Tree::from_data(&curve.data());
    let history = UndoManager::new(&tree, HistoryLimits::default());
    (tree, history)
}

impl CurveEditor {
    fn new(link: EditorLink, curve: Curve) -> Self {
        let version = curve.version();
        let (tree, history) = new_tree(&curve);
        Self {
            line: Line::new(points_of(&tree.to_data())),
            link,
            curve,
            version,
            tree,
            history,
            chosen: None,
            is_dragging: false,
            input: 0.0,
            buttons: None,
        }
    }

    fn points(&self) -> Vec<(f64, f64)> {
        let children = self.tree.children();
        let read = |point: &Tree, name: &str| point.get(name).and_then(|value| value.as_f64());
        let points = children.iter();
        points
            .map(|point| {
                (
                    read(point, "x").unwrap_or(0.0),
                    read(point, "y").unwrap_or(0.0),
                )
            })
            .collect()
    }

    fn place(size: Size, (x, y): (f64, f64)) -> Point {
        let (width, height) = (size.width - 2.0 * REACH, size.height - 2.0 * REACH);
        Point::new(
            REACH + (x + 1.0) / 2.0 * width,
            REACH + (1.0 - y) / 2.0 * height,
        )
    }

    fn value(size: Size, at: Point) -> (f64, f64) {
        let (width, height) = (size.width - 2.0 * REACH, size.height - 2.0 * REACH);
        let x = (at.x - REACH) / width.max(1.0) * 2.0 - 1.0;
        let y = 1.0 - (at.y - REACH) / height.max(1.0) * 2.0;
        (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))
    }

    fn point_at(&self, size: Size, at: Point) -> Option<usize> {
        let points = self.points().into_iter().enumerate();
        let distances = points.map(|(index, point)| (index, Self::place(size, point).distance(at)));
        let near = distances.filter(|(_, distance)| *distance <= REACH);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    /// Passes the tree on to the sound and the host.
    fn changed(&mut self, context: &mut Context<'_>) {
        let data = self.tree.to_data();
        self.line = Line::new(points_of(&data));
        self.curve.set(data);
        self.link.state_changed();
        self.show_history(context);
        context.repaint();
    }

    fn show_history(&self, context: &mut Context<'_>) {
        let can = [self.history.undo_name(), self.history.redo_name()];
        for (button, name) in self.buttons.iter().flatten().zip(can) {
            if context.tree.is_enabled(*button) != name.is_some() {
                context.tree.set_enabled(*button, name.is_some());
            }
        }
    }

    fn travel(&mut self, is_undo: bool, context: &mut Context<'_>) {
        let result = if is_undo {
            self.history.undo()
        } else {
            self.history.redo()
        };
        if result.unwrap_or(true) {
            self.chosen = None;
            self.changed(context);
        }
    }

    fn move_to(&mut self, (x, y): (f64, f64), context: &mut Context<'_>) {
        let points = self.points();
        let Some((index, point)) = self
            .chosen
            .and_then(|index| Some((index, self.tree.child(index)?)))
        else {
            return;
        };
        let last = points.len() - 1;
        if index > 0 && index < last {
            let (low, high) = (points[index - 1].0 + GAP, points[index + 1].0 - GAP);
            point.set("x", x.min(high).max(low));
        }
        point.set("y", y.clamp(-1.0, 1.0));
        self.changed(context);
    }

    fn add(&mut self, at: (f64, f64), context: &mut Context<'_>) {
        let points = self.points();
        let index = points.partition_point(|point| point.0 < at.0);
        let is_free = index > 0
            && index < points.len()
            && at.0 - points[index - 1].0 >= GAP
            && points[index].0 - at.0 >= GAP;
        if !is_free || points.len() >= MOST_POINTS {
            return;
        }
        self.history.begin("Add point");
        if self.tree.insert(index, &point(at)).is_ok() {
            self.chosen = Some(index);
            self.changed(context);
        }
    }

    fn remove(&mut self, index: usize, context: &mut Context<'_>) {
        if index == 0 || index + 1 >= self.tree.child_count() {
            return;
        }
        self.history.begin("Remove point");
        if self.tree.remove_child(index).is_ok() {
            self.chosen = None;
            self.changed(context);
        }
    }

    fn down(&mut self, pointer: &Pointer, context: &mut Context<'_>) {
        let size = context.size();
        let found = self.point_at(size, pointer.position);
        match (found, pointer.clicks) {
            (Some(index), 2) => self.remove(index, context),
            (None, 2) => self.add(Self::value(size, pointer.position), context),
            _ => {
                self.chosen = found;
                self.is_dragging = found.is_some();
                self.history.begin("Move point");
            }
        }
        context.repaint();
    }

    fn key(&mut self, press: &KeyPress, context: &mut Context<'_>) -> bool {
        if let Key::Character(text) = &press.key {
            let is_redo = text.eq_ignore_ascii_case("y")
                || text.eq_ignore_ascii_case("z") && press.modifiers.contains(Modifiers::SHIFT);
            let is_undo = text.eq_ignore_ascii_case("z") && !is_redo;
            if press.has_command() && (is_undo || is_redo) {
                self.travel(is_undo, context);
                return true;
            }
            return false;
        }
        let Some(index) = self.chosen else {
            return false;
        };
        let (x, y) = self.points()[index];
        let to = match press.key {
            Key::Named(NamedKey::ArrowLeft) => (x - NUDGE, y),
            Key::Named(NamedKey::ArrowRight) => (x + NUDGE, y),
            Key::Named(NamedKey::ArrowUp) => (x, y + NUDGE),
            Key::Named(NamedKey::ArrowDown) => (x, y - NUDGE),
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => {
                self.remove(index, context);
                return true;
            }
            _ => return false,
        };
        if !press.is_repeat {
            self.history.begin("Move point");
        }
        self.move_to(to, context);
        true
    }

    /// Shows a curve that a preset or the host loaded, and the level that plays.
    fn follow(&mut self, context: &mut Context<'_>) {
        let version = self.curve.version();
        if version != self.version {
            self.version = version;
            (self.tree, self.history) = new_tree(&self.curve);
            self.line = Line::new(points_of(&self.tree.to_data()));
            self.chosen = None;
            self.is_dragging = false;
            self.show_history(context);
            context.repaint();
        }
        let input = self.curve.input();
        if (input - self.input).abs() > 0.002 {
            self.input = input;
            context.repaint();
        }
    }
}

impl Component for CurveEditor {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        let width = width.unwrap_or(300.0);
        Size::new(width, width.min(200.0))
    }

    fn describe(&self, size: Size, _theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(Role::List, "Curve");
        let points = self.points();
        let count = points.len();
        for (index, (x, y)) in points.into_iter().enumerate() {
            let name = format!("Point {}", index + 1);
            let text = format!("input {x:.2}, output {y:.2}");
            let mut part = Description::new(Role::ListItem, name).value(text);
            part.is_selected = Some(self.chosen == Some(index));
            part.place = Some((index, count));
            let area = Circle::new(Self::place(size, (x, y)), RADIUS).bounding_box();
            shown = shown.part(index as u32, area, part);
        }
        shown.focus = self.chosen.map(|chosen| chosen as u32);
        Some(shown)
    }

    fn act(&mut self, part: Option<u32>, action: &AccessAction, context: &mut Context<'_>) -> bool {
        let point = part.map(|part| part as usize);
        let point = point.filter(|point| *point < self.tree.child_count());
        if point.is_none() || *action != AccessAction::Press {
            return false;
        }
        self.chosen = point;
        context.repaint();
        true
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (size, theme) = (paint.size, paint.theme);
        let colors = theme.colors;
        paint.fill_rounded(paint.bounds(), theme.radius, colors.surface);
        let grid = colors.control.multiply_alpha(0.5);
        for part in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let line = |from, to| Segment::new(Self::place(size, from), Self::place(size, to));
            let opacity = if part == 0.0 { 1.0 } else { 0.5 };
            for line in [
                line((part, -1.0), (part, 1.0)),
                line((-1.0, part), (1.0, part)),
            ] {
                paint.stroke(&line.to_path(0.1), 1.0, grid.multiply_alpha(opacity));
            }
        }
        let steps = (size.width / 2.0).max(2.0) as usize;
        let mut path = BezPath::new();
        for step in 0..=steps {
            let x = step as f64 / steps as f64 * 2.0 - 1.0;
            let at = Self::place(size, (x, self.line.at(x)));
            if step == 0 {
                path.move_to(at);
            } else {
                path.line_to(at);
            }
        }
        paint.stroke(&path, 2.0, colors.accent);
        let ball = |input: f64| Self::place(size, (input, self.line.at(input)));
        for input in [self.input, -self.input] {
            if input != 0.0 {
                let ball = Circle::new(ball(input), 7.0).to_path(0.1);
                let color = colors.text.multiply_alpha(0.35);
                paint.graphics.fill(&ball, Fill::NonZero, &color.into());
            }
        }
        for (index, point) in self.points().into_iter().enumerate() {
            let circle = Circle::new(Self::place(size, point), RADIUS).to_path(0.1);
            let is_chosen = self.chosen == Some(index);
            let color = if is_chosen {
                colors.text
            } else {
                colors.accent
            };
            paint.graphics.fill(&circle, Fill::NonZero, &color.into());
            paint.stroke(&circle, 1.5, colors.background);
        }
        if paint.shows_focus {
            let area = paint.bounds().inset(-1.0).to_rounded_rect(theme.radius);
            paint.stroke(&area.to_path(0.1), 1.5, colors.accent);
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Frame(_) => {
                self.follow(context);
                false
            }
            Event::Down(pointer) if pointer.button == PointerButton::Left => {
                self.down(pointer, context);
                true
            }
            Event::Drag(pointer) => {
                if self.is_dragging {
                    self.move_to(Self::value(context.size(), pointer.position), context);
                }
                true
            }
            Event::Up(_) | Event::Cancel => {
                self.is_dragging = false;
                true
            }
            Event::KeyDown(press) => self.key(press, context),
            _ => false,
        }
    }
}
