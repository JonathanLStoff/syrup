use std::collections::{BTreeSet, HashSet};
use std::hash::Hash;

use syrup_graphics::geometry::{Point, Rect};

use super::list::{List, Row, Rows, Selection};
use crate::{Context, Description, Key, KeyPress, NamedKey, Paint, Role, Theme};

const INDENT: f64 = 16.0;

/// What a [`TreeView`] shows. The children of a closed node are not asked for.
pub trait Nodes: 'static {
    type Id: Clone + Eq + Hash + 'static;

    /// The children of a node, or the top nodes for `None`.
    fn children(&self, id: Option<&Self::Id>) -> Vec<Self::Id>;

    fn has_children(&self, id: &Self::Id) -> bool;

    fn text(&self, id: &Self::Id) -> String;

    /// Draws a node. By default it is its text.
    fn paint(&mut self, id: &Self::Id, row: &Row, paint: &mut Paint<'_>) {
        let text = self.text(id);
        paint.theme.look.row_text(paint, row, &text);
    }

    /// Runs after the user selected other nodes.
    fn selected(&mut self, ids: &[Self::Id], context: &mut Context<'_>) {
        let _ = (ids, context);
    }

    /// Runs after a double click or Enter.
    fn opened(&mut self, id: &Self::Id, context: &mut Context<'_>) {
        let _ = (id, context);
    }
}

struct Line<I> {
    id: I,
    depth: usize,
    is_parent: bool,
}

/// The visible nodes of a tree as rows.
pub struct TreeRows<N: Nodes> {
    pub nodes: N,
    lines: Vec<Line<N::Id>>,
    open: HashSet<N::Id>,
}

impl<N: Nodes> std::fmt::Debug for TreeRows<N> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TreeRows")
            .field("lines", &self.lines.len())
            .finish_non_exhaustive()
    }
}

/// Nodes with children that open and close.
pub type TreeView<N> = List<TreeRows<N>>;

impl<N: Nodes> TreeView<N> {
    pub fn tree(nodes: N) -> Self {
        let mut rows = TreeRows {
            nodes,
            lines: Vec::new(),
            open: HashSet::new(),
        };
        rows.refresh();
        Self::new(rows)
    }

    pub fn is_open(&self, id: &N::Id) -> bool {
        self.rows.open.contains(id)
    }

    pub fn set_open(&mut self, id: &N::Id, is_open: bool, context: &mut Context<'_>) {
        let mut selection = self.selection().clone();
        self.rows.open_node(id, is_open, &mut selection);
        self.changed(context);
        self.select(selection, context);
    }

    /// Call this after the nodes changed. The selection stays on the same nodes.
    pub fn nodes_changed(&mut self, context: &mut Context<'_>) {
        let mut selection = self.selection().clone();
        self.rows.keep(&mut selection, |rows| rows.refresh());
        self.changed(context);
        self.select(selection, context);
    }
}

impl<N: Nodes> TreeRows<N> {
    fn refresh(&mut self) {
        self.lines.clear();
        let top = self.nodes.children(None);
        let mut waiting: Vec<_> = top.into_iter().rev().map(|id| (id, 0)).collect();
        while let Some((id, depth)) = waiting.pop() {
            let is_parent = self.nodes.has_children(&id);
            if is_parent && self.open.contains(&id) {
                let children = self.nodes.children(Some(&id)).into_iter().rev();
                waiting.extend(children.map(|child| (child, depth + 1)));
            }
            self.lines.push(Line {
                id,
                depth,
                is_parent,
            });
        }
    }

    /// Changes the lines, and moves a selection along with its nodes.
    fn keep(&mut self, selection: &mut Selection, change: impl FnOnce(&mut Self)) {
        let id = |row: usize| self.lines.get(row).map(|line| line.id.clone());
        let selected: HashSet<_> = selection.rows.iter().filter_map(|row| id(*row)).collect();
        let current = selection.current.and_then(id);
        let anchor = selection.anchor.and_then(id);
        change(self);
        let mut rows = BTreeSet::new();
        (selection.current, selection.anchor) = (None, None);
        for (row, line) in self.lines.iter().enumerate() {
            if selected.contains(&line.id) {
                rows.insert(row);
            }
            if current.as_ref() == Some(&line.id) {
                selection.current = Some(row);
            }
            if anchor.as_ref() == Some(&line.id) {
                selection.anchor = Some(row);
            }
        }
        selection.rows = rows;
    }

    fn open_node(&mut self, id: &N::Id, is_open: bool, selection: &mut Selection) {
        self.keep(selection, |rows| {
            if is_open {
                rows.open.insert(id.clone());
            } else {
                rows.open.remove(id);
            }
            rows.refresh();
        });
    }

    fn arrow(&self, index: usize) -> f64 {
        self.lines[index].depth as f64 * INDENT
    }
}

impl<N: Nodes> Rows for TreeRows<N> {
    fn count(&self) -> usize {
        self.lines.len()
    }

    fn height(&self, theme: &Theme) -> f64 {
        (f64::from(theme.text.size) * 1.8).round()
    }

    fn paint(&mut self, row: &Row, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let left = row.area.x0 + self.arrow(row.index);
        let line = &self.lines[row.index];
        if line.is_parent {
            let area = Rect::new(left, row.area.y0, left + INDENT, row.area.y1);
            let is_open = self.open.contains(&line.id);
            theme.look.tree_arrow(paint, area, is_open);
        }
        let mut row = *row;
        row.area.x0 = left + INDENT;
        self.nodes.paint(&line.id, &row, paint);
    }

    fn role(&self) -> Role {
        Role::Tree
    }

    fn describe(&self, index: usize) -> Description {
        let line = &self.lines[index];
        let mut shown = Description::new(Role::TreeItem, self.nodes.text(&line.id));
        shown.level = Some(line.depth);
        shown.is_open = line.is_parent.then(|| self.open.contains(&line.id));
        shown
    }

    fn set_open(&mut self, index: usize, is_open: bool, selection: &mut Selection) {
        let id = self.lines[index].id.clone();
        self.open_node(&id, is_open, selection);
    }

    fn selected(&mut self, selection: &Selection, context: &mut Context<'_>) {
        let rows = selection.rows.iter();
        let ids: Vec<_> = rows
            .filter_map(|row| Some(self.lines.get(*row)?.id.clone()))
            .collect();
        self.nodes.selected(&ids, context);
    }

    fn opened(&mut self, index: usize, context: &mut Context<'_>) {
        self.nodes.opened(&self.lines[index].id, context);
    }

    fn clicked(
        &mut self,
        index: usize,
        at: Point,
        selection: &mut Selection,
        _context: &mut Context<'_>,
    ) -> bool {
        let arrow = self.arrow(index);
        let line = &self.lines[index];
        if !line.is_parent || at.x < arrow || at.x >= arrow + INDENT {
            return false;
        }
        let id = line.id.clone();
        self.open_node(&id, !self.open.contains(&id), selection);
        true
    }

    fn key(
        &mut self,
        press: &KeyPress,
        selection: &mut Selection,
        context: &mut Context<'_>,
    ) -> bool {
        let is_right = match press.key {
            Key::Named(NamedKey::ArrowRight) => true,
            Key::Named(NamedKey::ArrowLeft) => false,
            _ => return false,
        };
        let current = selection.current.filter(|row| *row < self.lines.len());
        let Some(current) = current.filter(|_| press.modifiers.is_empty()) else {
            return false;
        };
        let line = &self.lines[current];
        let (id, depth) = (line.id.clone(), line.depth);
        let is_open = self.open.contains(&id);
        let target = match (is_right, line.is_parent, is_open) {
            (true, true, false) | (false, true, true) => {
                self.open_node(&id, is_right, selection);
                return true;
            }
            (true, true, true) => Some(current + 1),
            (true, false, _) => None,
            (false, _, _) => self.lines[..current]
                .iter()
                .rposition(|line| line.depth < depth),
        };
        if let Some(target) = target.filter(|row| *row < self.lines.len()) {
            *selection = Selection::one(target);
            self.selected(selection, context);
        }
        true
    }
}
