use std::cell::RefCell;
use std::rc::Rc;

use syrup_graphics::Fonts;
use syrup_graphics::geometry::{Point, Rect, Size};

use super::line_height;
use super::list::{List, Row, Rows, Selection};
use super::scroll::{Bar, wheel_delta};
use crate::{
    AccessAction, Component, Context, CursorIcon, Description, Event, Handle, Paint, PointerButton,
    Role, Theme,
};

const LEAST_WIDTH: f64 = 24.0;
/// How close to an edge the pointer changes the width of a column.
const EDGE: f64 = 5.0;

/// What a [`Table`] shows. Only the cells in view are asked for.
pub trait Cells: 'static {
    fn count(&self) -> usize;

    fn text(&self, row: usize, column: usize) -> String;

    /// Draws a cell. By default it is its text.
    fn paint(&mut self, column: usize, cell: &Row, paint: &mut Paint<'_>) {
        let text = self.text(cell.index, column);
        paint.theme.look.row_text(paint, cell, &text);
    }

    /// Sorts the rows after a click on the title of a column. Nothing is selected after that.
    fn sort(&mut self, column: usize, is_ascending: bool) {
        let _ = (column, is_ascending);
    }

    /// Runs after the user selected other rows.
    fn selected(&mut self, selection: &Selection, context: &mut Context<'_>) {
        let _ = (selection, context);
    }

    /// Runs after a double click or Enter.
    fn opened(&mut self, row: usize, context: &mut Context<'_>) {
        let _ = (row, context);
    }
}

#[derive(Clone, Debug)]
pub struct Column {
    title: String,
    width: f64,
    is_sortable: bool,
}

impl Column {
    pub fn new(title: impl Into<String>, width: f64) -> Self {
        Self {
            title: title.into(),
            width: width.max(LEAST_WIDTH),
            is_sortable: false,
        }
    }

    /// Calls [`Cells::sort`] after a click on the title.
    pub fn sortable(mut self) -> Self {
        self.is_sortable = true;
        self
    }
}

#[derive(Debug, Default)]
struct Shared {
    columns: Vec<Column>,
    offset: f64,
}

impl Shared {
    fn width(&self) -> f64 {
        self.columns.iter().map(|column| column.width).sum()
    }

    /// Where each column is from left to right.
    fn places(&self) -> Vec<(f64, f64)> {
        let mut left = -self.offset;
        let columns = self.columns.iter();
        columns
            .map(|column| {
                let place = (left, left + column.width);
                left = place.1;
                place
            })
            .collect()
    }
}

struct TableRows<C> {
    cells: C,
    shared: Rc<RefCell<Shared>>,
}

impl<C: Cells> Rows for TableRows<C> {
    fn count(&self) -> usize {
        self.cells.count()
    }

    fn paint(&mut self, row: &Row, paint: &mut Paint<'_>) {
        let places = self.shared.borrow().places();
        for (column, (left, right)) in places.into_iter().enumerate() {
            if right <= row.area.x0 || left >= row.area.x1 {
                continue;
            }
            let mut cell = *row;
            (cell.area.x0, cell.area.x1) = (left, right);
            paint.graphics.save();
            paint.graphics.clip_rect(cell.area);
            self.cells.paint(column, &cell, paint);
            paint.graphics.restore();
        }
    }

    fn selected(&mut self, selection: &Selection, context: &mut Context<'_>) {
        self.cells.selected(selection, context);
    }

    fn describe(&self, index: usize) -> Description {
        let shared = self.shared.borrow();
        let cells = shared.columns.iter().enumerate().map(|(column, title)| {
            let text = self.cells.text(index, column);
            format!("{}: {text}", title.title)
        });
        let cells: Vec<_> = cells.collect();
        Description::new(Role::ListItem, cells.join(", "))
    }

    fn opened(&mut self, index: usize, context: &mut Context<'_>) {
        self.cells.opened(index, context);
    }
}

#[derive(Clone, Copy, Debug)]
enum Held {
    /// The edge of a column, and how far beside it the pointer is.
    Edge(usize, f64),
    Title(usize),
    Bar,
}

/// Rows with columns. The user can change their widths and sort by them.
pub struct Table<C> {
    rows: Option<TableRows<C>>,
    selects_many: bool,
    list: Option<Handle<List<TableRows<C>>>>,
    shared: Rc<RefCell<Shared>>,
    bar: Bar,
    sorted: Option<(usize, bool)>,
    held: Option<Held>,
}

impl<C> std::fmt::Debug for Table<C> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Table")
            .field("shared", &self.shared)
            .field("sorted", &self.sorted)
            .finish_non_exhaustive()
    }
}

impl<C: Cells> Table<C> {
    pub fn new(columns: Vec<Column>, cells: C) -> Self {
        let shared = Rc::new(RefCell::new(Shared {
            columns,
            offset: 0.0,
        }));
        Self {
            rows: Some(TableRows {
                cells,
                shared: Rc::clone(&shared),
            }),
            selects_many: false,
            list: None,
            shared,
            bar: Bar::new(false),
            sorted: None,
            held: None,
        }
    }

    /// Lets the user select several rows with Shift and with Ctrl or Command.
    pub fn select_many(mut self) -> Self {
        self.selects_many = true;
        self
    }

    /// The widths of the columns, for saving them.
    pub fn widths(&self) -> Vec<f64> {
        let shared = self.shared.borrow();
        shared.columns.iter().map(|column| column.width).collect()
    }

    /// Changes the cells and draws them again.
    pub fn update_cells<T>(
        &mut self,
        context: &mut Context<'_>,
        change: impl FnOnce(&mut C) -> T,
    ) -> Option<T> {
        context.tree.update(self.list?, |list, context| {
            let result = change(&mut list.rows.cells);
            list.changed(context);
            result
        })
    }

    pub fn selection(&self, tree: &crate::Tree) -> Selection {
        let list = self.list.and_then(|list| tree.get(list));
        list.map(|list| list.selection().clone())
            .unwrap_or_default()
    }

    fn header(&self, size: Size, theme: &Theme) -> Rect {
        Rect::new(0.0, 0.0, size.width, line_height(&theme.text))
    }

    /// The edge or the title at a point of the header.
    fn part_at(&self, x: f64) -> Option<Held> {
        let places = self.shared.borrow().places();
        let edges = places.iter().enumerate().rev();
        let mut edges = edges.map(|(column, (_, right))| (column, x - right));
        let edge = edges.find(|(_, distance)| distance.abs() <= EDGE);
        let title = || {
            places
                .iter()
                .position(|(left, right)| x >= *left && x < *right)
        };
        edge.map(|(column, distance)| Held::Edge(column, distance))
            .or_else(|| title().map(Held::Title))
    }

    fn sort(&mut self, column: usize, context: &mut Context<'_>) {
        if !self.shared.borrow().columns[column].is_sortable {
            return;
        }
        let is_ascending = self.sorted != Some((column, true));
        self.sorted = Some((column, is_ascending));
        if let Some(list) = self.list {
            context.tree.update(list, |list, context| {
                list.rows.cells.sort(column, is_ascending);
                list.clear(context);
            });
        }
        context.repaint();
    }

    fn scrolled(&mut self, context: &mut Context<'_>) {
        self.shared.borrow_mut().offset = self.bar.offset();
        context.repaint();
    }

    fn drag(&mut self, x: f64, at: Point, area: Rect, context: &mut Context<'_>) {
        match self.held {
            Some(Held::Edge(column, distance)) => {
                let left = self.shared.borrow().places()[column].0;
                let width = (x - distance - left).max(LEAST_WIDTH);
                self.shared.borrow_mut().columns[column].width = width;
                self.layout(context);
                context.repaint();
            }
            Some(Held::Bar) if self.bar.drag(at, area) => self.scrolled(context),
            _ => {}
        }
    }
}

impl<C: Cells> Component for Table<C> {
    fn attached(&mut self, context: &mut Context<'_>) {
        if let Some(rows) = self.rows.take() {
            let mut list = List::new(rows);
            if self.selects_many {
                list = list.select_many();
            }
            self.list = Some(context.add(list));
        }
    }

    fn layout(&mut self, context: &mut Context<'_>) {
        let size = context.size();
        let header = self.header(size, &context.theme());
        let width = self.shared.borrow().width();
        self.bar.set_sizes(width, size.width);
        self.shared.borrow_mut().offset = self.bar.offset();
        let bottom = if width > size.width { 10.0 } else { 0.0 };
        if let Some(list) = self.list {
            let end = (size.height - bottom).max(header.y1);
            let area = Rect::new(0.0, header.y1, size.width, end);
            context.tree.set_bounds(list, area);
        }
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let header = self.header(paint.size, theme);
        let shared = self.shared.borrow();
        for (column, (left, right)) in shared.places().into_iter().enumerate() {
            let sorted = self.sorted.filter(|(sorted, _)| *sorted == column);
            let area = Rect::new(left, header.y0, right, header.y1);
            let title = &shared.columns[column].title;
            theme.look.column_title(
                paint,
                area,
                title,
                sorted.map(|(_, is_ascending)| is_ascending),
            );
        }
        self.bar.paint(paint, paint.bounds());
    }

    fn measure(&self, _fonts: &mut Fonts, theme: &Theme, width: Option<f64>) -> Size {
        let own = self.shared.borrow().width();
        Size::new(width.unwrap_or(own), line_height(&theme.text) * 9.0)
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        let area = context.size().to_rect();
        let header = self.header(context.size(), &context.theme());
        match event {
            Event::Down(pointer) if pointer.button == PointerButton::Left => {
                self.held = if self.bar.grab(pointer.position, area) {
                    self.scrolled(context);
                    Some(Held::Bar)
                } else if header.contains(pointer.position) {
                    self.part_at(pointer.position.x)
                } else {
                    None
                };
                self.held.is_some()
            }
            Event::Drag(pointer) => {
                self.drag(pointer.position.x, pointer.position, area, context);
                true
            }
            Event::Up(pointer) => {
                self.bar.release();
                if let Some(Held::Title(column)) = self.held.take()
                    && header.contains(pointer.position)
                    && matches!(self.part_at(pointer.position.x), Some(Held::Title(now)) if now == column)
                {
                    self.sort(column, context);
                }
                context.repaint();
                true
            }
            Event::Cancel => {
                self.bar.release();
                self.held = None;
                true
            }
            Event::Wheel(wheel) => {
                let has_moved = self.bar.scroll_to(self.bar.offset() - wheel_delta(wheel).x);
                if has_moved {
                    self.scrolled(context);
                }
                has_moved
            }
            _ => false,
        }
    }

    fn describe(&self, size: Size, theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(Role::Table, "");
        let header = self.header(size, theme);
        let shared = self.shared.borrow();
        for (column, (left, right)) in shared.places().into_iter().enumerate() {
            let title = &shared.columns[column];
            let role = if title.is_sortable {
                Role::Button
            } else {
                Role::Label
            };
            let mut part = Description::new(role, title.title.as_str());
            part.value = self
                .sorted
                .filter(|(sorted, _)| *sorted == column)
                .map(|(_, is_up)| if is_up { "ascending" } else { "descending" }.to_owned());
            let area = Rect::new(left, header.y0, right, header.y1);
            shown = shown.part(column as u32, area, part);
        }
        Some(shown)
    }

    fn act(&mut self, part: Option<u32>, action: &AccessAction, context: &mut Context<'_>) -> bool {
        let count = self.shared.borrow().columns.len();
        let column = part.map(|part| part as usize);
        let column = column.filter(|column| *column < count && *action == AccessAction::Press);
        if let Some(column) = column {
            self.sort(column, context);
        }
        column.is_some()
    }

    fn cursor(&self, point: Point) -> CursorIcon {
        match self.held.or_else(|| self.part_at(point.x)) {
            Some(Held::Edge(..)) => CursorIcon::ColResize,
            _ => CursorIcon::Default,
        }
    }
}
