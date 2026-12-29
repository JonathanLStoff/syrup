use syrup_graphics::geometry::{Point, Rect, Size};
use taffy::prelude::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
    NodeId, Style, TaffyMaxContent, TaffyTree, auto, fr, length, line, span,
};

use crate::{Component, ComponentId, Context, Handle, Tree};

/// How children stand across a row or a column, or in the cells of a grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    /// Fills the space.
    #[default]
    Fill,
    Start,
    Center,
    End,
}

/// What happens with the space that the children leave.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// Between the children.
    Between,
    /// Between and around the children, all gaps equal.
    Evenly,
}

/// The size of a column or a row of a grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Track {
    Points(f32),
    /// A share of the space that the others leave.
    Share(f32),
    /// As large as its content.
    Content,
}

/// The place of a child in a [`Panel`]. Without a size, the child gets the one from
/// [`Component::measure`].
#[derive(Clone, Debug, Default)]
pub struct Item {
    style: Style,
    narrow: Option<(f64, Box<Item>)>,
}

impl Item {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes a share of the space that is left. Children with 2 get twice as much as with 1.
    pub fn grow(mut self, share: f32) -> Self {
        self.style.flex_grow = share;
        self
    }

    /// Never gets smaller than its size.
    pub fn rigid(mut self) -> Self {
        self.style.flex_shrink = 0.0;
        self
    }

    pub fn width(mut self, points: f32) -> Self {
        self.style.size.width = length(points);
        self
    }

    pub fn height(mut self, points: f32) -> Self {
        self.style.size.height = length(points);
        self
    }

    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.style.min_size = taffy::Size {
            width: length(width),
            height: length(height),
        };
        self
    }

    pub fn max_size(mut self, width: f32, height: f32) -> Self {
        self.style.max_size = taffy::Size {
            width: length(width),
            height: length(height),
        };
        self
    }

    /// Keeps the width at a multiple of the height.
    pub fn aspect_ratio(mut self, ratio: f32) -> Self {
        self.style.aspect_ratio = (ratio > 0.0).then_some(ratio);
        self
    }

    /// Leaves space on all sides.
    pub fn margin(self, points: f32) -> Self {
        self.margins(points, points, points, points)
    }

    pub fn margins(mut self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        self.style.margin = taffy::Rect {
            left: length(left),
            top: length(top),
            right: length(right),
            bottom: length(bottom),
        };
        self
    }

    /// Replaces [`Panel::align`] for this child.
    pub fn align(mut self, align: Align) -> Self {
        self.style.align_self = Some(align.into());
        self.style.justify_self = Some(align.into());
        self
    }

    /// The column and the row in a grid, counted from 0. Others fill the free cells in order.
    pub fn cell(mut self, column: u16, row: u16) -> Self {
        let place = |index: u16| line(index.min(9_999) as i16 + 1);
        self.style.grid_column.start = place(column);
        self.style.grid_row.start = place(row);
        self
    }

    /// Takes the place of `other` while the window is narrower than this many points.
    pub fn narrow(mut self, below: f64, other: Self) -> Self {
        self.narrow = Some((below, Box::new(other)));
        self
    }

    fn style(&self, window: f64) -> &Style {
        match &self.narrow {
            Some((below, other)) if window < *below => other.style(window),
            _ => &self.style,
        }
    }

    /// How many columns and rows of a grid the child covers.
    pub fn spans(mut self, columns: u16, rows: u16) -> Self {
        self.style.grid_column.end = span(columns.max(1));
        self.style.grid_row.end = span(rows.max(1));
        self
    }
}

type Add = Box<dyn FnOnce(&mut Context<'_>) -> ComponentId>;

/// Places its children in a row, a column or a grid, like the web does.
///
/// ```
/// use syrup_gui_basics::{Button, Item, Label, Panel, Tree};
///
/// let panel = Panel::row()
///     .gap(8.0)
///     .padding(12.0)
///     .with(Label::new("Preset"), Item::new().grow(1.0))
///     .with(Button::new("Save"), Item::new());
/// let tree = Tree::new(panel);
/// ```
#[derive(Default)]
pub struct Panel {
    style: Style,
    narrow: Option<(f64, Box<Panel>)>,
    waiting: Vec<(Add, Item)>,
    children: Vec<(ComponentId, Item)>,
}

impl std::fmt::Debug for Panel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Panel")
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}

impl Panel {
    pub fn row() -> Self {
        Self::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            ..Style::default()
        })
    }

    pub fn column() -> Self {
        Self::new(Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        })
    }

    /// Rows appear as they are needed, as high as their content.
    pub fn grid(columns: &[Track]) -> Self {
        Self::new(Style {
            display: Display::Grid,
            grid_template_columns: columns.iter().map(|track| (*track).into()).collect(),
            ..Style::default()
        })
    }

    fn new(style: Style) -> Self {
        Self {
            style,
            ..Self::default()
        }
    }

    /// Sets the first rows of a grid.
    pub fn rows(mut self, rows: &[Track]) -> Self {
        self.style.grid_template_rows = rows.iter().map(|track| (*track).into()).collect();
        self
    }

    /// Leaves space between the children.
    pub fn gap(self, points: f32) -> Self {
        self.gaps(points, points)
    }

    pub fn gaps(mut self, between_columns: f32, between_rows: f32) -> Self {
        self.style.gap = taffy::Size {
            width: length(between_columns),
            height: length(between_rows),
        };
        self
    }

    /// Leaves space on the inside of all sides.
    pub fn padding(self, points: f32) -> Self {
        self.paddings(points, points, points, points)
    }

    pub fn paddings(mut self, left: f32, top: f32, right: f32, bottom: f32) -> Self {
        self.style.padding = taffy::Rect {
            left: length(left),
            top: length(top),
            right: length(right),
            bottom: length(bottom),
        };
        self
    }

    /// Starts another line when a row or a column is full.
    pub fn wrap(mut self) -> Self {
        self.style.flex_wrap = FlexWrap::Wrap;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.style.align_items = align.into();
        self.style.justify_items = align.into();
        self
    }

    pub fn justify(mut self, justify: Justify) -> Self {
        self.style.justify_content = match justify {
            Justify::Start => JustifyContent::START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::END,
            Justify::Between => JustifyContent::SPACE_BETWEEN,
            Justify::Evenly => JustifyContent::SPACE_EVENLY,
        };
        self
    }

    /// Places the children like `other` while the window is narrower than this many points. The
    /// children of `other` do not count.
    ///
    /// ```
    /// use syrup_gui_basics::{Item, Label, Panel, Track};
    ///
    /// let one = Track::Share(1.0);
    /// let knobs = Panel::row()
    ///     .narrow(600.0, Panel::grid(&[one, one, one]).gap(8.0))
    ///     .with(Label::new("Drive"), Item::new().grow(1.0));
    /// ```
    pub fn narrow(mut self, below: f64, other: Self) -> Self {
        self.narrow = Some((below, Box::new(other)));
        self
    }

    pub(crate) fn has_narrow(&self) -> bool {
        self.narrow.is_some() || self.children.iter().any(|(_, item)| item.narrow.is_some())
    }

    fn style(&self, window: f64) -> &Style {
        match &self.narrow {
            Some((below, other)) if window < *below => other.style(window),
            _ => &self.style,
        }
    }

    /// Adds a child as soon as the panel is in a tree.
    pub fn with<T: Component>(mut self, child: T, item: Item) -> Self {
        let add = Box::new(move |context: &mut Context<'_>| context.add(child).id());
        self.waiting.push((add, item));
        self
    }

    /// Adds a child to a panel that is in a tree.
    pub fn add<T: Component>(
        &mut self,
        child: T,
        item: Item,
        context: &mut Context<'_>,
    ) -> Handle<T> {
        let child = context.add(child);
        self.children.push((child.id(), item));
        context.tree.place(context.id());
        context.size_changed();
        child
    }

    /// Changes the place of a child.
    pub fn set_item(
        &mut self,
        child: impl Into<ComponentId>,
        item: Item,
        context: &mut Context<'_>,
    ) {
        let child = child.into();
        if let Some((_, old)) = self.children.iter_mut().find(|(id, _)| *id == child) {
            *old = item;
            context.tree.place(context.id());
            context.size_changed();
        }
    }

    fn build(
        &self,
        tree: &Tree,
        taffy: &mut TaffyTree<ComponentId>,
        outer: Style,
    ) -> Result<NodeId, taffy::TaffyError> {
        let window = tree.bounds(tree.root()).width();
        let mut nodes = Vec::new();
        for (id, item) in &self.children {
            if !tree.contains(*id) || !tree.is_visible(*id) {
                continue;
            }
            let node = match tree.get(Handle::<Self>::new(*id)) {
                Some(panel) => panel.build(tree, taffy, item.style(window).clone())?,
                None => taffy.new_leaf(item.style(window).clone())?,
            };
            taffy.set_node_context(node, Some(*id))?;
            nodes.push(node);
        }
        let own = self.style(window).clone();
        let style = Style {
            size: outer.size,
            min_size: outer.min_size,
            max_size: outer.max_size,
            aspect_ratio: outer.aspect_ratio,
            margin: outer.margin,
            align_self: outer.align_self,
            justify_self: outer.justify_self,
            flex_grow: outer.flex_grow,
            flex_shrink: outer.flex_shrink,
            grid_row: outer.grid_row,
            grid_column: outer.grid_column,
            ..own
        };
        taffy.new_with_children(style, &nodes)
    }

    /// Finds the size of the panel and the places of its children.
    fn solve(
        &self,
        tree: &mut Tree,
        width: Option<f64>,
        height: Option<f64>,
    ) -> Result<(Size, Vec<(ComponentId, Rect)>), taffy::TaffyError> {
        let mut taffy = TaffyTree::new();
        let points = |points: Option<f64>| -> Dimension {
            points.map_or(auto(), |points| length(points as f32))
        };
        let outer = Style {
            size: taffy::Size {
                width: points(width),
                height: points(height),
            },
            ..Style::default()
        };
        let root = self.build(tree, &mut taffy, outer)?;
        taffy.compute_layout_with_measure(
            root,
            taffy::Size::MAX_CONTENT,
            |inputs, _, id, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, space| match id {
                        Some(id) => measure(tree, *id, known, space.width),
                        None => taffy::Size::ZERO,
                    },
                )
            },
        )?;
        let mut places = Vec::new();
        for node in taffy.children(root)? {
            let place = taffy.layout(node)?;
            let corner = Point::new(place.location.x.into(), place.location.y.into());
            let size = Size::new(place.size.width.into(), place.size.height.into());
            if let Some(id) = taffy.get_node_context(node) {
                places.push((*id, Rect::from_origin_size(corner, size)));
            }
        }
        let size = taffy.layout(root)?.size;
        Ok((Size::new(size.width.into(), size.height.into()), places))
    }

    pub(crate) fn wanted_size(&self, tree: &mut Tree, width: Option<f64>) -> Size {
        match self.solve(tree, width, None) {
            Ok((size, _)) => size,
            Err(_) => Size::ZERO,
        }
    }
}

fn measure(
    tree: &mut Tree,
    id: ComponentId,
    known: taffy::Size<Option<f32>>,
    space: AvailableSpace,
) -> taffy::Size<f32> {
    let most = match space {
        AvailableSpace::Definite(most) => most,
        AvailableSpace::MinContent => 0.0,
        AvailableSpace::MaxContent => f32::INFINITY,
    };
    let mut wanted = tree.measure(id, known.width.map(f64::from));
    if known.width.is_none() && wanted.width > f64::from(most) {
        wanted = tree.measure(id, Some(most.into()));
    }
    taffy::Size {
        width: known.width.unwrap_or(wanted.width as f32),
        height: known.height.unwrap_or(wanted.height as f32),
    }
}

impl Component for Panel {
    fn attached(&mut self, context: &mut Context<'_>) {
        for (add, item) in std::mem::take(&mut self.waiting) {
            self.children.push((add(context), item));
        }
    }

    fn layout(&mut self, context: &mut Context<'_>) {
        self.children
            .retain(|(child, _)| context.tree.contains(*child));
        let size = context.size();
        if let Ok((_, places)) = self.solve(context.tree, Some(size.width), Some(size.height)) {
            for (child, bounds) in places {
                context.tree.set_bounds(child, bounds);
            }
        }
    }

    fn is_hit(&self, _point: Point, _size: Size) -> bool {
        false
    }
}

impl From<Align> for AlignItems {
    fn from(align: Align) -> Self {
        match align {
            Align::Fill => Self::STRETCH,
            Align::Start => Self::START,
            Align::Center => Self::CENTER,
            Align::End => Self::END,
        }
    }
}

impl From<Track> for taffy::GridTemplateComponent<String> {
    fn from(track: Track) -> Self {
        match track {
            Track::Points(points) => length(points),
            Track::Share(share) => fr(share),
            Track::Content => auto(),
        }
    }
}
