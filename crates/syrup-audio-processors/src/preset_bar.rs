use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use syrup_audio_processors_headless::{PresetError, PresetFilter, PresetInfo, PresetManager, Slot};
use syrup_gui_basics::graphics::geometry::{BezPath, Point, Rect, Size, Vec2};
use syrup_gui_basics::graphics::{Fill, TextAlign};
use syrup_gui_basics::{
    Button, Component, ComponentId, Context, Description, Event, Handle, Item, Label, List, Number,
    Paint, Panel, Popover, Role, Row, Rows, Selection, TextField, Toggle, Tree,
};

use crate::EditorLink;

/// Under this name the window remembers the preset until it opens again.
const KEPT: &str = "syrup.preset";
const CHECK: Duration = Duration::from_millis(250);
const LIST_SIZE: Size = Size::new(380.0, 340.0);
const TOUCH_HEIGHT: f64 = 480.0;
/// How wide the marks at the end of a row are.
const MARK: f64 = 26.0;
/// The room for the scroll bar.
const EDGE: f64 = 10.0;

type Shared = Rc<RefCell<PresetManager>>;

/// Shows the preset in use, with a searchable list, saving, favorites, undo and A/B comparison.
pub struct PresetBar {
    link: EditorLink,
    presets: Shared,
    content: Option<ComponentId>,
    parts: Option<Parts>,
    since_check: Duration,
}

#[derive(Clone, Copy)]
struct Parts {
    name: Handle<Button>,
    undo: Handle<Button>,
    slot: Handle<Button>,
}

impl std::fmt::Debug for PresetBar {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PresetBar")
            .field("link", &self.link)
            .finish_non_exhaustive()
    }
}

fn log(result: Result<(), PresetError>) {
    if let Err(error) = result {
        tracing::warn!("the preset did not load: {error}");
    }
}

impl PresetBar {
    pub fn new(link: &EditorLink, presets: PresetManager) -> Self {
        Self {
            link: link.clone(),
            presets: Rc::new(RefCell::new(presets)),
            content: None,
            parts: None,
            since_check: Duration::ZERO,
        }
    }

    /// A button that changes the presets and then shows what is in use.
    fn button(
        &self,
        text: &str,
        context: &Context<'_>,
        run: impl Fn(&mut PresetManager, &EditorLink) + 'static,
    ) -> Button {
        let (link, presets) = (self.link.clone(), Rc::clone(&self.presets));
        let bar = context.handle::<Self>();
        Button::new(text).on_click(move |context| {
            run(&mut presets.borrow_mut(), &link);
            context.tree.update(bar, |bar, _| bar.since_check = CHECK);
        })
    }

    fn step(&self, text: &str, steps: isize, context: &Context<'_>) -> Button {
        self.button(text, context, move |presets, link| {
            if let Some(id) = presets.neighbor(steps).map(|entry| entry.id.clone()) {
                log(presets.load(&id, link));
            }
        })
    }

    fn show(&self, tree: &mut Tree) {
        let Some(parts) = self.parts else {
            return;
        };
        let presets = self.presets.borrow();
        if let Some(entry) = presets.current() {
            self.link.params().keep(KEPT, entry.id.clone());
        }
        let name = presets.current().map(|entry| entry.info.name.as_str());
        let mark = if presets.is_changed(self.link.params()) {
            " *"
        } else {
            ""
        };
        let name = format!("{}{mark}", name.unwrap_or("Presets"));
        let slot = if presets.slot() == Slot::A { "A" } else { "B" };
        tree.set_access_name(parts.name, format!("Presets: {name}"));
        tree.set_access_name(parts.slot, format!("Slot {slot}, change slot"));
        for (button, text) in [(parts.name, name.as_str()), (parts.slot, slot)] {
            tree.update(button, |button, context| {
                if button.text() != text {
                    button.set_text(text, context);
                }
            });
        }
        if tree.is_enabled(parts.undo) != presets.can_undo() {
            tree.set_enabled(parts.undo, presets.can_undo());
        }
    }

    fn open(link: &EditorLink, presets: &Shared, context: &mut Context<'_>) {
        let theme = context.theme();
        let row = context.tree.parent(context.id());
        let anchor = row
            .filter(|_| theme.is_touch)
            .unwrap_or_else(|| context.id());
        let corner = context.tree.position(anchor);
        let anchor = context.tree.bounds(anchor).size().to_rect() + corner.to_vec2();
        let size = if theme.is_touch {
            Size::new(anchor.width(), TOUCH_HEIGHT)
        } else {
            Size::new(LIST_SIZE.width.max(anchor.width()), LIST_SIZE.height)
        };
        let list = PresetList {
            link: link.clone(),
            presets: Rc::clone(presets),
            content: None,
        };
        Popover::open(context.tree, list, anchor, size, theme);
    }
}

impl Component for PresetBar {
    fn attached(&mut self, context: &mut Context<'_>) {
        if let Err(error) = self.presets.borrow_mut().refresh() {
            tracing::warn!("the presets could not be read: {error}");
        }
        if let Some(id) = self.link.params().kept().get(KEPT) {
            let _ = self.presets.borrow_mut().resume(id, self.link.params());
        }
        let (link, presets) = (self.link.clone(), Rc::clone(&self.presets));
        let name = Button::new("Presets");
        let name = name.on_click(move |context| Self::open(&link, &presets, context));
        let undo = self.button("Undo", context, |presets, link| {
            presets.undo(link);
        });
        let slot = self.button("A", context, |presets, link| presets.switch_slot(link));
        let row = Panel::row()
            .gap(4.0)
            .with(self.step("\u{2039}", -1, context), Item::new().rigid())
            .with(name, Item::new().grow(1.0).min_size(0.0, 0.0))
            .with(self.step("\u{203a}", 1, context), Item::new().rigid())
            .with(undo, Item::new().rigid())
            .with(slot, Item::new().rigid());
        let row = context.add(row);
        self.content = Some(row.id());
        if let [previous, name, next, undo, slot] = *context.tree.children(row) {
            context.tree.set_access_name(previous, "Previous preset");
            context.tree.set_access_name(next, "Next preset");
            self.parts = Some(Parts {
                name: Handle::new(name),
                undo: Handle::new(undo),
                slot: Handle::new(slot),
            });
        }
        self.show(context.tree);
        context.set_animated(true);
    }

    fn content(&self) -> Option<ComponentId> {
        self.content
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if let Event::Frame(elapsed) = event {
            self.since_check += *elapsed;
            if self.since_check >= CHECK {
                self.since_check = Duration::ZERO;
                self.show(context.tree);
            }
        }
        false
    }
}

enum Line {
    Category(String),
    Preset {
        id: String,
        name: String,
        author: String,
        is_factory: bool,
        is_favorite: bool,
    },
}

/// The rows of the list, grouped by category.
struct Lines {
    link: EditorLink,
    presets: Shared,
    filter: PresetFilter,
    lines: Vec<Line>,
    /// The user preset that goes away after one more click.
    doomed: Option<usize>,
    /// Name and category for saving.
    fields: Option<[Handle<TextField>; 2]>,
}

impl Lines {
    fn read(&mut self) {
        let presets = self.presets.borrow();
        let mut groups: Vec<(String, Vec<Line>)> = Vec::new();
        for entry in presets.search(&self.filter) {
            let line = Line::Preset {
                id: entry.id.clone(),
                name: entry.info.name.clone(),
                author: entry.info.author.clone(),
                is_factory: entry.is_factory,
                is_favorite: presets.is_favorite(&entry.id),
            };
            let category = &entry.info.category;
            match groups.iter_mut().find(|(name, _)| name == category) {
                Some((_, lines)) => lines.push(line),
                None => groups.push((category.clone(), vec![line])),
            }
        }
        self.doomed = None;
        self.lines.clear();
        for (category, lines) in groups {
            let title = if category.is_empty() {
                "Other".to_owned()
            } else {
                category
            };
            self.lines.push(Line::Category(title));
            self.lines.extend(lines);
        }
    }

    /// Puts the name and category of the preset in use into the fields for saving.
    fn show_info(&self, tree: &mut Tree) {
        let presets = self.presets.borrow();
        let (Some(fields), Some(entry)) = (self.fields, presets.current()) else {
            return;
        };
        let texts = [&entry.info.name, &entry.info.category];
        for (field, text) in fields.into_iter().zip(texts) {
            tree.update(field, |field, context| field.set_text(text, context));
        }
    }

    fn in_use(&self) -> Option<usize> {
        let presets = self.presets.borrow();
        let current = &presets.current()?.id;
        let is_current = |line: &Line| matches!(line, Line::Preset { id, .. } if id == current);
        self.lines.iter().position(is_current)
    }
}

fn star(center: Point) -> BezPath {
    let mut path = BezPath::new();
    for index in 0..10 {
        let angle = f64::from(index) * std::f64::consts::PI / 5.0;
        let radius = if index % 2 == 0 { 6.5 } else { 2.8 };
        let point = center + Vec2::new(angle.sin() * radius, -angle.cos() * radius);
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    path.close_path();
    path
}

fn cross(center: Point) -> BezPath {
    let mut path = BezPath::new();
    for (from, to) in [((-3.5, -3.5), (3.5, 3.5)), ((-3.5, 3.5), (3.5, -3.5))] {
        path.move_to(center + from);
        path.line_to(center + to);
    }
    path
}

impl Rows for Lines {
    fn count(&self) -> usize {
        self.lines.len()
    }

    fn describe(&self, index: usize) -> Description {
        match &self.lines[index] {
            Line::Category(name) => Description::new(Role::Heading, name.as_str()),
            Line::Preset { name, author, .. } => {
                let mut shown = Description::new(Role::ListItem, name.as_str());
                shown.value = Some(author.clone()).filter(|author| !author.is_empty());
                shown
            }
        }
    }

    fn paint(&mut self, row: &Row, paint: &mut Paint<'_>) {
        let (mut area, theme) = (row.area, paint.theme);
        area.x1 -= EDGE;
        let colors = theme.colors;
        match &self.lines[row.index] {
            Line::Category(name) => {
                let mut style = theme.text.clone();
                style.size *= 0.85;
                let area = Rect::new(area.x0 + 8.0, area.y0 + 6.0, area.x1, area.y1);
                paint.text(name, &style, area, colors.weak_text);
            }
            Line::Preset {
                name,
                author,
                is_factory,
                is_favorite,
                ..
            } => {
                let is_doomed = self.doomed == Some(row.index);
                let end = area.x1 - MARK - if *is_factory { 0.0 } else { MARK };
                let half = area.x0
                    + (end - area.x0)
                        * if author.is_empty() && !is_doomed {
                            1.0
                        } else {
                            0.6
                        };
                let left = Rect::new(area.x0 + 8.0, area.y0, half, area.y1);
                paint.text(name, &theme.text, left, colors.text);
                let mut style = theme.text.clone();
                style.align = TextAlign::End;
                let right = Rect::new(half, area.y0, end - 4.0, area.y1);
                if is_doomed {
                    paint.text("Delete?", &style, right, colors.accent);
                } else {
                    paint.text(author, &style, right, colors.weak_text);
                }
                let middle = Point::new(area.x1 - MARK / 2.0, area.center().y);
                if *is_favorite {
                    let color = colors.accent.into();
                    paint.graphics.fill(&star(middle), Fill::NonZero, &color);
                } else {
                    paint.stroke(&star(middle), 1.0, colors.weak_text);
                }
                if !is_factory {
                    let middle = middle - (MARK, 0.0);
                    paint.stroke(&cross(middle), 1.5, colors.weak_text);
                }
            }
        }
    }

    fn selected(&mut self, selection: &Selection, context: &mut Context<'_>) {
        self.doomed = None;
        let line = selection.current.and_then(|index| self.lines.get(index));
        if let Some(Line::Preset { id, .. }) = line {
            log(self.presets.borrow_mut().load(id, &self.link));
            self.show_info(context.tree);
        }
    }

    fn clicked(
        &mut self,
        index: usize,
        at: Point,
        selection: &mut Selection,
        context: &mut Context<'_>,
    ) -> bool {
        let Some(Line::Preset {
            id,
            is_factory,
            is_favorite,
            ..
        }) = self.lines.get_mut(index)
        else {
            return true;
        };
        let from_end = context.size().width - EDGE - at.x;
        if from_end < MARK {
            *is_favorite = !*is_favorite;
            let result = self.presets.borrow_mut().set_favorite(id, *is_favorite);
            if let Err(error) = result {
                tracing::warn!("the favorites were not saved: {error}");
            }
        } else if from_end < 2.0 * MARK && !*is_factory {
            if self.doomed != Some(index) {
                self.doomed = Some(index);
            } else if let Err(error) = self.presets.borrow_mut().delete(id) {
                tracing::warn!("the preset was not deleted: {error}");
            } else {
                self.read();
                *selection = self.in_use().map(Selection::one).unwrap_or_default();
            }
        } else {
            return false;
        }
        context.repaint();
        true
    }
}

/// The contents of the popover: search, list and saving.
struct PresetList {
    link: EditorLink,
    presets: Shared,
    content: Option<ComponentId>,
}

fn refill(list: Handle<List<Lines>>, tree: &mut Tree, change: impl FnOnce(&mut Lines)) {
    tree.update(list, |list, context| {
        change(&mut list.rows);
        list.rows.read();
        let selection = list.rows.in_use().map(Selection::one);
        list.select(selection.unwrap_or_default(), context);
        list.changed(context);
    });
}

/// What the new preset replaces, if the user has one of that name.
fn replaced(presets: &PresetManager, name: &str) -> Option<PresetInfo> {
    let name = name.trim().to_lowercase();
    let entries = presets.entries().iter();
    let mut own = entries.filter(|entry| !entry.is_factory);
    let old = own.find(|entry| entry.info.name.to_lowercase() == name)?;
    Some(old.info.clone())
}

impl PresetList {
    fn save(
        link: &EditorLink,
        presets: &Shared,
        fields: [Handle<TextField>; 2],
        tree: &Tree,
    ) -> Result<(), PresetError> {
        let text = |field| {
            tree.get(field)
                .map_or("", TextField::text)
                .trim()
                .to_owned()
        };
        let [name, category] = fields.map(text);
        let mut presets = presets.borrow_mut();
        let old = replaced(&presets, &name);
        let replaces = old.is_some();
        let info = PresetInfo {
            name,
            category,
            ..old.unwrap_or_default()
        };
        presets.save(info, link.params(), replaces).map(drop)
    }
}

impl Component for PresetList {
    fn attached(&mut self, context: &mut Context<'_>) {
        let lines = Lines {
            link: self.link.clone(),
            presets: Rc::clone(&self.presets),
            filter: PresetFilter::default(),
            lines: Vec::new(),
            doomed: None,
            fields: None,
        };
        let panel = context.add(Panel::column().gap(6.0));
        self.content = Some(panel.id());
        let whole = panel;
        context.tree.update(panel, |panel, context| {
            let top = panel.add(Panel::row().gap(8.0), Item::new().rigid(), context);
            let list = List::new(lines);
            let list = panel.add(list, Item::new().grow(1.0).min_size(0.0, 0.0), context);
            let bottom = panel.add(Panel::row().gap(6.0), Item::new().rigid(), context);
            let problem = panel.add(Label::new(""), Item::new().rigid(), context);
            context.tree.set_visible(problem, false);

            context.tree.update(top, |top, context| {
                let search = TextField::new("")
                    .hint("Search")
                    .on_change(move |text, context| {
                        let text = text.to_owned();
                        refill(list, context.tree, |lines| lines.filter.text = text);
                    });
                let off = Number::new(0.0, 1.0, 0.0).step(1.0);
                let favorites = Toggle::new("Favorites", off).on_change(move |is_on, context| {
                    refill(list, context.tree, |lines| {
                        lines.filter.only_favorites = is_on
                    });
                });
                top.add(search, Item::new().grow(1.0).min_size(0.0, 0.0), context);
                top.add(favorites, Item::new().rigid(), context);
            });

            let (link, presets) = (self.link.clone(), Rc::clone(&self.presets));
            context.tree.update(bottom, |bottom, context| {
                let field = Item::new().grow(1.0).min_size(0.0, 0.0);
                let name = TextField::new("").hint("Preset name");
                let name = bottom.add(name, field.clone(), context);
                let category = TextField::new("").hint("Category");
                let category = bottom.add(category, field, context);
                context.tree.update(list, |list, context| {
                    list.rows.fields = Some([name, category]);
                    list.rows.show_info(context.tree);
                });
                let save = Button::new("Save").on_click(move |context| {
                    let result = Self::save(&link, &presets, [name, category], context.tree);
                    let text = result.as_ref().err().map(ToString::to_string);
                    context.tree.set_visible(problem, text.is_some());
                    context.tree.update(problem, |label, context| {
                        label.set_text(text.unwrap_or_default(), context);
                    });
                    context.tree.place(whole);
                    if result.is_ok() {
                        refill(list, context.tree, |_| {});
                    }
                });
                bottom.add(save, Item::new().rigid(), context);
            });
            refill(list, context.tree, |_| {});
        });
    }

    fn content(&self) -> Option<ComponentId> {
        self.content
    }
}
