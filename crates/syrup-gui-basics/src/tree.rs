use std::any::Any;
use std::cell::Cell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::time::{Duration, Instant};

use cursor_icon::CursorIcon;
use slotmap::{SecondaryMap, SlotMap, new_key_type};
use syrup_animation::{Animation, AnimationId, Animator};
use syrup_graphics::geometry::{Affine, Point, Rect, Size};
use syrup_graphics::{BlendMode, Fonts, GraphicsContext};

use crate::component::{Component, Context, Paint, is_tab};
use crate::input::{Event, Pointer, PointerButton, PointerKind};
use crate::theme::Theme;
use crate::{AccessAction, AccessNode, Description, Panel, ScrollView};

/// How far a finger moves before it scrolls.
pub(crate) const SLOP: f64 = 8.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// How far apart the two clicks of a double click may be.
fn click_distance(pointer: &Pointer) -> f64 {
    if pointer.kind == PointerKind::Touch {
        24.0
    } else {
        4.0
    }
}
const MOST_AREAS: usize = 8;
/// Stops components that answer each other forever, because that would freeze the host.
const MOST_REACTIONS: usize = 100_000;

new_key_type! {
    /// Names a component of a [`Tree`]. It stays invalid after the component is gone.
    pub struct ComponentId;
}

/// A [`ComponentId`] that knows the type of its component.
pub struct Handle<T> {
    id: ComponentId,
    kind: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    /// A handle to a component whose type is known. With a wrong type, it finds nothing.
    pub fn new(id: ComponentId) -> Self {
        Self {
            id,
            kind: PhantomData,
        }
    }

    pub fn id(self) -> ComponentId {
        self.id
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Handle<T> {}

impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.id.fmt(formatter)
    }
}

impl<T> From<Handle<T>> for ComponentId {
    fn from(handle: Handle<T>) -> Self {
        handle.id
    }
}

struct Node {
    component: Option<Box<dyn Component>>,
    kind: &'static str,
    parent: Option<ComponentId>,
    children: Vec<ComponentId>,
    bounds: Rect,
    opacity: f32,
    is_visible: bool,
    is_enabled: bool,
    is_animated: bool,
    is_placed: bool,
    is_overlay: bool,
    theme: Option<Rc<Theme>>,
}

/// One drawing of one component, for finding slow or needless repaints.
#[derive(Clone, Debug)]
pub struct PaintRecord {
    pub id: ComponentId,
    /// The name of the Rust type.
    pub kind: &'static str,
    /// The repainted part in points of the window.
    pub area: Rect,
    /// The time without the children. A graphics card draws later, so its work is not in here.
    pub duration: Duration,
}

/// The parts of an overlay that need windows of their own.
struct Popups {
    owner: ComponentId,
    areas: Vec<Rect>,
    is_dirty: bool,
}

#[cfg(all(feature = "window", target_os = "linux"))]
struct WithBar {
    content: ComponentId,
    bar: Option<ComponentId>,
}

#[cfg(all(feature = "window", target_os = "linux"))]
impl Component for WithBar {
    fn layout(&mut self, context: &mut Context<'_>) {
        let size = context.size();
        let bar = self.bar.map_or(0.0, |bar| {
            let height = context.tree.measure(bar, None).height;
            context
                .tree
                .set_bounds(bar, Rect::new(0.0, 0.0, size.width, height));
            height
        });
        let content = Rect::new(0.0, bar, size.width, size.height.max(bar));
        context.tree.set_bounds(self.content, content);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let color = paint.theme.colors.surface;
        paint
            .graphics
            .fill_rect(paint.size.to_rect(), &color.into());
    }
}

type Space = dyn Fn() -> Option<Rect>;

struct Click {
    pointer: Pointer,
    time: Instant,
}

/// All components of a window.
pub struct Tree {
    nodes: SlotMap<ComponentId, Node>,
    root: ComponentId,
    fonts: Fonts,
    theme: Rc<Theme>,
    focus: Option<ComponentId>,
    shows_focus: bool,
    /// What the mouse is over, from the root to the front.
    hovered: Vec<ComponentId>,
    captures: Vec<(u64, ComponentId)>,
    last_click: Option<Click>,
    dirty: Vec<Rect>,
    popups: Vec<Popups>,
    space: Option<Box<Space>>,
    has_new_menus: bool,
    /// The names for screen readers that the interface gave.
    names: SecondaryMap<ComponentId, String>,
    waiting: VecDeque<(ComponentId, Event)>,
    unplaced: VecDeque<ComponentId>,
    is_settling: bool,
    depth: usize,
    records: Option<Vec<PaintRecord>>,
    animator: Animator<Self>,
    /// What the host wants, for the window to follow.
    #[cfg(all(
        feature = "window",
        any(windows, target_os = "ios", target_os = "macos", target_os = "linux")
    ))]
    pub(crate) zoom: f64,
}

impl std::fmt::Debug for Tree {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Tree")
            .field("components", &self.nodes.len())
            .field("focus", &self.focus)
            .finish_non_exhaustive()
    }
}

impl Tree {
    /// Makes a tree with a component that fills the window.
    pub fn new<T: Component>(root: T) -> Self {
        let mut nodes = SlotMap::with_key();
        let id = nodes.insert(node(root, None));
        let mut tree = Self {
            nodes,
            root: id,
            fonts: Fonts::new(),
            theme: Rc::default(),
            focus: None,
            shows_focus: false,
            hovered: Vec::new(),
            captures: Vec::new(),
            last_click: None,
            dirty: Vec::new(),
            popups: Vec::new(),
            space: None,
            has_new_menus: false,
            names: SecondaryMap::new(),
            waiting: VecDeque::new(),
            unplaced: VecDeque::new(),
            is_settling: false,
            depth: 0,
            records: None,
            animator: Animator::new(),
            #[cfg(all(
                feature = "window",
                any(windows, target_os = "ios", target_os = "macos", target_os = "linux")
            ))]
            zoom: 1.0,
        };
        tree.call(id, |component, context| component.attached(context));
        tree
    }

    pub fn root(&self) -> ComponentId {
        self.root
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.fonts
    }

    /// Adds a component in front of the other children of `parent`.
    ///
    /// If the parent is gone, the component is dropped and the handle stays invalid.
    pub fn add<T: Component>(&mut self, parent: impl Into<ComponentId>, component: T) -> Handle<T> {
        let parent = parent.into();
        let id = if self.nodes.contains_key(parent) {
            let id = self.nodes.insert(node(component, Some(parent)));
            self.nodes[parent].children.push(id);
            self.call(id, |component, context| component.attached(context));
            id
        } else {
            ComponentId::default()
        };
        Handle::new(id)
    }

    /// Adds a component in front of everything. It always fills the window.
    pub fn add_overlay<T: Component>(&mut self, component: T, theme: Rc<Theme>) -> Handle<T> {
        let handle = self.add(self.root, component);
        self.nodes[handle.id].theme = Some(theme);
        self.nodes[handle.id].is_overlay = true;
        let size = self.bounds(self.root).size();
        self.set_bounds(handle, size.to_rect());
        handle
    }

    /// The part of the screen that popups can use, in points of the window. `None` if they have to
    /// stay in the window.
    pub fn popup_space(&self) -> Option<Rect> {
        self.space.as_ref()?()
    }

    /// Lets overlays use more than the window. Whoever sets this shows [`Tree::popups`] in windows
    /// of their own, as [`crate::ChildWindow`] and [`crate::AppWindow`] do.
    pub fn set_popup_space(&mut self, space: impl Fn() -> Option<Rect> + 'static) {
        self.space = Some(Box::new(space));
    }

    /// Shows parts of an overlay in windows of their own. The areas are in points of the window.
    pub fn set_popups(&mut self, overlay: impl Into<ComponentId>, areas: Vec<Rect>) {
        let owner = overlay.into();
        let old = self.popups.iter().position(|popups| popups.owner == owner);
        match old {
            Some(index) if self.popups[index].areas == areas => {}
            _ => {
                self.popups.retain(|popups| popups.owner != owner);
                if !areas.is_empty() && self.contains(owner) {
                    self.popups.push(Popups {
                        owner,
                        areas,
                        is_dirty: true,
                    });
                }
            }
        }
    }

    /// The parts of overlays that need windows of their own, from the back to the front.
    pub fn popups(&self) -> impl Iterator<Item = (ComponentId, Rect)> + '_ {
        self.popups.iter().flat_map(|popups| {
            let areas = popups.areas.iter();
            areas.map(|area| (popups.owner, *area))
        })
    }

    /// Whether popups changed since the last call.
    pub fn take_dirty_popups(&mut self) -> bool {
        let popups = self.popups.iter_mut();
        popups.fold(false, |is_dirty, popups| {
            is_dirty | std::mem::take(&mut popups.is_dirty)
        })
    }

    /// Draws one of [`Tree::popups`] with its corner at 0, 0.
    pub fn paint_popup(
        &mut self,
        overlay: ComponentId,
        area: Rect,
        graphics: &mut dyn GraphicsContext,
    ) {
        if !self.contains(overlay) {
            return;
        }
        let theme = Rc::clone(&self.theme);
        graphics.save();
        graphics.transform(Affine::translate(-area.origin().to_vec2()));
        self.paint_node(overlay, graphics, area, Some(area), true, &theme);
        graphics.restore();
    }

    /// Puts a bar above everything else.
    #[cfg(all(feature = "window", target_os = "linux"))]
    pub(crate) fn add_bar<T: Component>(&mut self, bar: T) {
        let content = self.root;
        let theme = self.nodes[content].theme.clone();
        self.root = self
            .nodes
            .insert(node(WithBar { content, bar: None }, None));
        let root = self.root;
        self.nodes[content].parent = Some(root);
        self.nodes[root].children.push(content);
        self.nodes[root].theme = theme;
        let bar = self.add(root, bar).id();
        self.update(Handle::<WithBar>::new(root), |frame, _| {
            frame.bar = Some(bar);
        });
    }

    /// Names a component for screen readers, instead of the name it gives itself.
    pub fn set_access_name(&mut self, id: impl Into<ComponentId>, name: impl Into<String>) {
        let id = id.into();
        if self.contains(id) {
            self.names.insert(id, name.into());
        }
    }

    pub(crate) fn describe(&self, id: ComponentId) -> Option<Description> {
        let component = self.nodes.get(id)?.component.as_ref()?;
        let mut shown = component.describe(self.bounds(id).size(), &self.theme(id))?;
        if let Some(name) = self.names.get(id) {
            shown.name.clone_from(name);
        }
        shown.is_disabled |= !self.is_enabled(id);
        Some(shown)
    }

    /// Everything that screen readers can find, from the back to the front.
    pub fn access_nodes(&self) -> Vec<AccessNode> {
        self.access_inside(self.root)
    }

    fn access_inside(&self, id: ComponentId) -> Vec<AccessNode> {
        if !self.is_visible(id) {
            return Vec::new();
        }
        let children = self.children(id).iter();
        let children = children.flat_map(|child| self.access_inside(*child));
        let Some(mut description) = self.describe(id) else {
            return children.collect();
        };
        let corner = self.position(id);
        let has_focus = self.focus == Some(id);
        let focus = description.focus.filter(|_| has_focus);
        let parts = std::mem::take(&mut description.parts);
        let has_focused_part = parts.iter().any(|part| Some(part.id) == focus);
        let parts = parts.into_iter().map(|part| AccessNode {
            component: id,
            part: Some(part.id),
            area: part.area + corner.to_vec2(),
            has_focus: Some(part.id) == focus,
            accepts_focus: false,
            description: part.description,
            children: Vec::new(),
        });
        vec![AccessNode {
            component: id,
            part: None,
            area: self.bounds(id).with_origin(corner),
            has_focus: has_focus && !has_focused_part,
            accepts_focus: self.accepts_focus(id) && self.is_usable(id),
            description,
            children: parts.chain(children).collect(),
        }]
    }

    /// Does what a screen reader asks for. Returns whether that worked.
    pub fn act(&mut self, id: ComponentId, part: Option<u32>, action: &AccessAction) -> bool {
        if !self.is_usable(id) {
            return false;
        }
        let act = |component: &mut dyn Component, context: &mut Context<'_>| {
            component.act(part, action, context)
        };
        if self.call(id, act).unwrap_or(false) {
            return true;
        }
        let reveals = *action == AccessAction::Reveal;
        if reveals {
            self.reveal(id);
        }
        reveals
    }

    /// Lets native menu bars ask for their lines again.
    pub fn menus_changed(&mut self) {
        self.has_new_menus = true;
    }

    #[cfg(all(
        feature = "window",
        any(windows, target_os = "macos", target_os = "linux")
    ))]
    pub(crate) fn take_new_menus(&mut self) -> bool {
        std::mem::take(&mut self.has_new_menus)
    }

    /// Removes a component and its children. The root stays.
    pub fn remove(&mut self, id: impl Into<ComponentId>) {
        let id = id.into();
        if id == self.root || !self.nodes.contains_key(id) {
            return;
        }
        self.repaint(id);
        let parent = self.nodes[id].parent;
        if let Some(parent) = parent {
            self.nodes[parent].children.retain(|child| *child != id);
        }
        let mut gone = vec![id];
        while let Some(id) = gone.pop() {
            if let Some(node) = self.nodes.remove(id) {
                self.names.remove(id);
                gone.extend(node.children);
            }
        }
        let nodes = &self.nodes;
        self.focus = self.focus.filter(|id| nodes.contains_key(*id));
        self.hovered.retain(|id| nodes.contains_key(*id));
        self.popups
            .retain(|popups| nodes.contains_key(popups.owner));
        self.captures.retain(|(_, id)| nodes.contains_key(*id));
        if let Some(parent) = parent.filter(|id| self.is_panel(*id)) {
            self.place(parent);
            self.size_changed(parent);
        }
    }

    pub fn contains(&self, id: impl Into<ComponentId>) -> bool {
        self.nodes.contains_key(id.into())
    }

    pub fn parent(&self, id: impl Into<ComponentId>) -> Option<ComponentId> {
        self.nodes.get(id.into())?.parent
    }

    /// The children from the back to the front.
    pub fn children(&self, id: impl Into<ComponentId>) -> &[ComponentId] {
        self.nodes.get(id.into()).map_or(&[], |node| &node.children)
    }

    /// Reads a component. `None` if it is gone or is handling an event right now.
    pub fn get<T: Component>(&self, handle: Handle<T>) -> Option<&T> {
        let component = self.nodes.get(handle.id)?.component.as_deref()?;
        (component as &dyn Any).downcast_ref()
    }

    /// Changes a component. `None` if it is gone or is handling an event right now.
    pub fn update<T: Component, R>(
        &mut self,
        handle: Handle<T>,
        change: impl FnOnce(&mut T, &mut Context<'_>) -> R,
    ) -> Option<R> {
        self.call(handle.id, |component, context| {
            let component: &mut dyn Any = component;
            Some(change(component.downcast_mut()?, context))
        })?
    }

    /// Lends out a component. What it causes runs as soon as nobody holds a component.
    fn call<R>(
        &mut self,
        id: ComponentId,
        run: impl FnOnce(&mut dyn Component, &mut Context<'_>) -> R,
    ) -> Option<R> {
        let mut component = self.nodes.get_mut(id)?.component.take()?;
        self.depth += 1;
        let mut context = Context { tree: self, id };
        let result = catch_unwind(AssertUnwindSafe(|| run(&mut *component, &mut context)));
        self.depth -= 1;
        if let Some(node) = self.nodes.get_mut(id) {
            node.component = Some(component);
        }
        let result = result.unwrap_or_else(|panic| {
            self.is_settling = false;
            resume_unwind(panic)
        });
        self.settle();
        Some(result)
    }

    /// Delivers waiting events and places children.
    fn settle(&mut self) {
        if self.is_settling || self.depth > 0 {
            return;
        }
        self.is_settling = true;
        for _ in 0..MOST_REACTIONS {
            if let Some((id, event)) = self.waiting.pop_front() {
                self.call(id, |component, context| component.event(&event, context));
            } else if let Some(id) = self.unplaced.pop_front() {
                if let Some(node) = self.nodes.get_mut(id) {
                    node.is_placed = true;
                }
                self.call(id, |component, context| component.layout(context));
            } else {
                break;
            }
        }
        self.is_settling = false;
    }

    /// Where a component is in its parent, in points.
    pub fn bounds(&self, id: impl Into<ComponentId>) -> Rect {
        self.nodes
            .get(id.into())
            .map_or(Rect::ZERO, |node| node.bounds)
    }

    pub fn set_bounds(&mut self, id: impl Into<ComponentId>, bounds: Rect) {
        let id = id.into();
        let Some(old) = self.nodes.get(id).map(|node| node.bounds) else {
            return;
        };
        if old == bounds {
            return;
        }
        self.repaint(id);
        self.nodes[id].bounds = bounds;
        self.repaint(id);
        if old.size() != bounds.size() {
            self.place(id);
        }
        if id == self.root && old.width() != bounds.width() {
            self.place_narrow_panels();
        }
        if id == self.root {
            for child in self.nodes[id].children.clone() {
                if self.nodes.get(child).is_some_and(|node| node.is_overlay) {
                    self.set_bounds(child, bounds.size().to_rect());
                }
            }
        }
    }

    /// Panels can change with the width of the window, even if they keep their own size.
    fn place_narrow_panels(&mut self) {
        let is_changing = |id: &ComponentId| {
            let component: Option<&dyn Any> =
                self.nodes[*id].component.as_deref().map(|it| it as _);
            let panel = component.and_then(|component| component.downcast_ref::<Panel>());
            panel.is_some_and(Panel::has_narrow)
        };
        let panels: Vec<_> = self.nodes.keys().filter(is_changing).collect();
        for panel in panels {
            self.place(panel);
        }
    }

    /// The theme of a component, which is its own or the one of its closest parent with a theme.
    pub fn theme(&self, id: impl Into<ComponentId>) -> Rc<Theme> {
        let theme = self.path(id.into());
        let theme = theme.filter_map(|id| self.nodes.get(id)?.theme.as_ref());
        Rc::clone(theme.into_iter().next().unwrap_or(&self.theme))
    }

    /// Changes how a component and its children look, and places them again.
    pub fn set_theme(&mut self, id: impl Into<ComponentId>, theme: Theme) {
        let id = id.into();
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        node.theme = Some(Rc::new(theme));
        self.repaint(id);
        let mut inner = vec![id];
        while let Some(id) = inner.pop() {
            inner.extend(self.children(id));
            self.place(id);
        }
    }

    fn is_panel(&self, id: ComponentId) -> bool {
        let node = self.nodes.get(id);
        node.is_some_and(|node| node.kind == std::any::type_name::<Panel>())
    }

    /// Lets the panels around a component place their children again, because the component wants
    /// another size now.
    pub fn size_changed(&mut self, id: impl Into<ComponentId>) {
        let outer: Vec<_> = self.path(id.into()).skip(1).collect();
        let panels = outer.iter().take_while(|id| self.follows_children(**id));
        let panels = panels.count();
        let view = outer.get(panels).copied();
        let view = view.filter(|id| self.is_scroll_view(*id));
        for id in outer[..panels].iter().copied().chain(view) {
            self.place(id);
        }
    }

    /// Whether the size of a component depends on its children. A component that is busy counts,
    /// because it cannot be asked.
    fn follows_children(&self, id: ComponentId) -> bool {
        self.is_panel(id) || {
            let component = self.nodes[id].component.as_ref();
            component.is_none_or(|component| component.content().is_some())
        }
    }

    fn is_scroll_view(&self, id: ComponentId) -> bool {
        self.nodes[id].kind == std::any::type_name::<ScrollView>()
    }

    /// The size a component wants. `width` is the space it has, if that is known.
    pub fn measure(&mut self, id: impl Into<ComponentId>, width: Option<f64>) -> Size {
        let id = id.into();
        if self.is_panel(id) {
            let size = self.call(id, |component, context| {
                let panel = (component as &mut dyn Any).downcast_mut::<Panel>()?;
                Some(panel.wanted_size(context.tree, width))
            });
            return size.flatten().unwrap_or_default();
        }
        let theme = self.theme(id);
        let component = self.nodes.get(id).and_then(|node| node.component.as_ref());
        if let Some(content) = component.and_then(|component| component.content()) {
            return self.measure(content, width);
        }
        component.map_or(Size::ZERO, |component| {
            component.measure(&mut self.fonts, &theme, width)
        })
    }

    /// Runs [`Component::layout`] again, for example after a child was added.
    pub fn place(&mut self, id: impl Into<ComponentId>) {
        let id = id.into();
        if let Some(node) = self.nodes.get_mut(id).filter(|node| node.is_placed) {
            node.is_placed = false;
            self.unplaced.push_back(id);
        }
        self.settle();
    }

    /// Hides a component and its children, or shows them again.
    pub fn set_visible(&mut self, id: impl Into<ComponentId>, is_visible: bool) {
        let id = id.into();
        if self.is_visible(id) == is_visible {
            return;
        }
        self.repaint(id);
        if let Some(node) = self.nodes.get_mut(id) {
            node.is_visible = is_visible;
        }
        self.repaint(id);
        self.size_changed(id);
        self.drop_unusable();
    }

    pub fn is_visible(&self, id: impl Into<ComponentId>) -> bool {
        self.nodes
            .get(id.into())
            .is_some_and(|node| node.is_visible)
    }

    /// A disabled component and its children get no input.
    pub fn set_enabled(&mut self, id: impl Into<ComponentId>, is_enabled: bool) {
        let id = id.into();
        if let Some(node) = self.nodes.get_mut(id) {
            node.is_enabled = is_enabled;
            self.repaint(id);
            self.drop_unusable();
        }
    }

    /// Whether a component and everything around it is enabled.
    pub fn is_enabled(&self, id: impl Into<ComponentId>) -> bool {
        let id = id.into();
        self.contains(id) && self.path(id).all(|id| self.nodes[id].is_enabled)
    }

    pub fn set_opacity(&mut self, id: impl Into<ComponentId>, opacity: f32) {
        let id = id.into();
        if let Some(node) = self.nodes.get_mut(id) {
            node.opacity = opacity;
            self.repaint(id);
        }
    }

    pub(crate) fn set_animated(&mut self, id: ComponentId, is_animated: bool) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.is_animated = is_animated;
        }
    }

    /// Runs animations of the whole window. With [`Context::animate`] a component runs its own.
    pub fn animator(&mut self) -> &mut Animator<Self> {
        &mut self.animator
    }

    /// Changes a component with each picture on the screen. Ends early if the component is gone.
    pub fn animate<T: Component>(
        &mut self,
        handle: Handle<T>,
        animation: Animation,
        mut step: impl FnMut(&mut T, f64, &mut Context<'_>) + 'static,
    ) -> AnimationId {
        let own_id = Rc::new(Cell::new(None));
        let id = Rc::clone(&own_id);
        let started = self
            .animator
            .start(animation, move |value, tree: &mut Self| {
                tree.update(handle, |component, context| step(component, value, context));
                if let Some(id) = id.get().filter(|_| !tree.contains(handle)) {
                    tree.animator.cancel(id);
                }
            });
        own_id.set(Some(started));
        started
    }

    /// Whether a component waits for [`Tree::frame`].
    pub fn is_animated(&self) -> bool {
        !self.animator.is_idle() || self.nodes.values().any(|node| node.is_animated)
    }

    /// Tells animated components that the screen shows a new picture.
    pub fn frame(&mut self, elapsed: Duration) {
        Animator::advance(self, elapsed, |tree| &mut tree.animator);
        let animated = self.nodes.iter().filter(|(_, node)| node.is_animated);
        let animated: Vec<_> = animated.map(|(id, _)| id).collect();
        for id in animated {
            if self.is_shown(id) {
                self.post(id, Event::Frame(elapsed));
            }
        }
        self.settle();
    }

    /// A component and everything around it, up to the root.
    fn path(&self, id: ComponentId) -> impl Iterator<Item = ComponentId> + '_ {
        std::iter::successors(Some(id), |id| self.nodes.get(*id)?.parent)
    }

    fn is_shown(&self, id: ComponentId) -> bool {
        self.contains(id) && self.path(id).all(|id| self.nodes[id].is_visible)
    }

    fn is_usable(&self, id: ComponentId) -> bool {
        self.is_shown(id) && self.is_enabled(id)
    }

    /// Where the top left corner of a component is in the window.
    pub fn position(&self, id: impl Into<ComponentId>) -> Point {
        let corners = self.path(id.into()).map(|id| self.bounds(id).origin());
        corners.fold(Point::ZERO, |sum, corner| sum + corner.to_vec2())
    }

    pub fn repaint(&mut self, id: impl Into<ComponentId>) {
        let id = id.into();
        for popups in &mut self.popups {
            popups.is_dirty |= popups.owner == id;
        }
        self.repaint_area(id, self.bounds(id).size().to_rect());
    }

    /// Draws a part of a component again. The area counts from its top left corner.
    pub fn repaint_area(&mut self, id: impl Into<ComponentId>, mut area: Rect) {
        let id = id.into();
        if !self.is_shown(id) {
            return;
        }
        let path: Vec<_> = self.path(id).collect();
        for id in path {
            let popups = self.popups.iter_mut();
            if let Some(popups) = popups.into_iter().find(|popups| popups.owner == id) {
                popups.is_dirty |= popups.areas.iter().any(|popup| popup.overlaps(area));
            }
            let bounds = self.nodes[id].bounds;
            area = area.intersect(bounds.size().to_rect()) + bounds.origin().to_vec2();
        }
        if area.is_zero_area() {
            return;
        }
        if self.dirty.len() >= MOST_AREAS {
            let all = self.dirty.drain(..).reduce(|sum, area| sum.union(area));
            self.dirty.extend(all);
        }
        while let Some(index) = self.dirty.iter().position(|other| other.overlaps(area)) {
            area = area.union(self.dirty.swap_remove(index));
        }
        self.dirty.push(area);
    }

    /// The parts of the window to draw again, in points. They do not overlap.
    pub fn take_dirty(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.dirty)
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Draws what is inside of `area`, which is in points of the window.
    pub fn paint(&mut self, graphics: &mut dyn GraphicsContext, area: Rect) {
        let theme = Rc::clone(&self.theme);
        self.paint_node(self.root, graphics, area, None, true, &theme);
    }

    fn paint_node(
        &mut self,
        id: ComponentId,
        graphics: &mut dyn GraphicsContext,
        area: Rect,
        popup: Option<Rect>,
        is_enabled: bool,
        theme: &Rc<Theme>,
    ) {
        let node = &mut self.nodes[id];
        let clip = popup.unwrap_or(node.bounds);
        let shown = area.intersect(clip);
        if !node.is_visible || node.opacity <= 0.0 || shown.is_zero_area() {
            return;
        }
        let Some(mut component) = node.component.take() else {
            return;
        };
        let (bounds, opacity) = (node.bounds, node.opacity);
        let is_enabled = is_enabled && node.is_enabled;
        let own_theme = node.theme.clone();
        let theme = own_theme.as_ref().unwrap_or(theme);
        graphics.save();
        graphics.transform(Affine::translate(bounds.origin().to_vec2()));
        graphics.clip_rect(clip - bounds.origin().to_vec2());
        if opacity < 1.0 {
            graphics.layer(opacity, BlendMode::default());
        }
        let started = Instant::now();
        component.paint(&mut self.painter(id, graphics, bounds, is_enabled, theme));
        let mut duration = started.elapsed();
        let inner = area - bounds.origin().to_vec2();
        let mut index = 0;
        while let Some(child) = self.nodes[id].children.get(index).copied() {
            self.paint_node(child, graphics, inner, None, is_enabled, theme);
            index += 1;
        }
        let started = Instant::now();
        component.paint_over(&mut self.painter(id, graphics, bounds, is_enabled, theme));
        duration += started.elapsed();
        graphics.restore();
        self.nodes[id].component = Some(component);
        if self.records.is_some() {
            let corner = self.position(id) - bounds.origin();
            let record = PaintRecord {
                id,
                kind: self.nodes[id].kind,
                area: shown + corner,
                duration,
            };
            self.records.get_or_insert_default().push(record);
        }
    }

    fn painter<'a>(
        &'a mut self,
        id: ComponentId,
        graphics: &'a mut dyn GraphicsContext,
        bounds: Rect,
        is_enabled: bool,
        theme: &'a Theme,
    ) -> Paint<'a> {
        let is_focused = self.focus == Some(id);
        Paint {
            graphics,
            theme,
            size: bounds.size(),
            is_enabled,
            is_hovered: self.hovered.contains(&id),
            is_pressed: self.captures.iter().any(|(_, captor)| *captor == id),
            is_focused,
            shows_focus: is_focused && self.shows_focus,
            fonts: &mut self.fonts,
        }
    }

    /// Starts or stops writing down what is drawn.
    pub fn set_recording(&mut self, is_recording: bool) {
        self.records = is_recording.then(Vec::new);
    }

    /// What was drawn since the last call.
    pub fn take_records(&mut self) -> Vec<PaintRecord> {
        self.records
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Gives an event of the window to the right components. Positions are in points of the
    /// window. Returns `false` if nobody wanted it, so that a plugin can pass keys on to its host.
    pub fn input(&mut self, event: &Event) -> bool {
        match event {
            Event::Move(pointer) => self.pointer_moved(event, pointer),
            Event::Down(pointer) => self.pointer_down(*pointer),
            Event::Up(pointer) => {
                let was_held = self.release(pointer.id, event);
                if pointer.kind == PointerKind::Touch {
                    self.hover(Vec::new());
                } else if self.captures.is_empty() {
                    self.hover(self.path_at(pointer.position));
                }
                was_held
            }
            Event::Cancel => {
                let captures = std::mem::take(&mut self.captures);
                for (_, id) in captures {
                    self.post(id, Event::Cancel);
                    self.repaint(id);
                }
                self.hover(Vec::new());
                self.settle();
                true
            }
            Event::Leave => {
                if self.captures.is_empty() {
                    self.hover(Vec::new());
                }
                true
            }
            Event::Wheel(wheel) => self.bubble_at(wheel.position, event),
            Event::Zoom(zoom) => self.bubble_at(zoom.position, event),
            Event::KeyDown(_) | Event::KeyUp(_) | Event::Text(_) => self.key(event),
            _ => false,
        }
    }

    fn pointer_moved(&mut self, event: &Event, pointer: &Pointer) -> bool {
        let captor = self.captures.iter().find(|(id, _)| *id == pointer.id);
        if let Some((_, captor)) = captor.copied() {
            if let Some(view) = self.view_to_scroll(captor, pointer) {
                self.release(pointer.id, &Event::Cancel);
                let event = Event::Down(*pointer).moved(-self.position(view).to_vec2());
                self.send(view, &event);
                self.captures.push((pointer.id, view));
                self.last_click = None;
                return true;
            }
            let is_far = |click: &mut Click| {
                click.pointer.position.distance(pointer.position) >= click_distance(pointer)
            };
            self.last_click.take_if(is_far);
            let event = Event::Drag(*pointer).moved(-self.position(captor).to_vec2());
            self.call(captor, |component, context| {
                component.event(&event, context)
            });
            return true;
        }
        if pointer.kind != PointerKind::Touch && self.captures.is_empty() {
            self.hover(self.path_at(pointer.position));
        }
        self.bubble_at(pointer.position, event)
    }

    /// The view that a finger scrolls instead of pressing the component where it went down.
    fn view_to_scroll(&self, captor: ComponentId, pointer: &Pointer) -> Option<ComponentId> {
        let click = self.last_click.as_ref()?;
        let is_scrolling = pointer.kind == PointerKind::Touch
            && click.pointer.id == pointer.id
            && click.pointer.position.distance(pointer.position) > SLOP;
        let component = self.nodes.get(captor)?.component.as_ref()?;
        if !is_scrolling || component.drags() {
            return None;
        }
        let outer = self.path(captor).skip(1);
        outer.into_iter().find(|id| self.is_scroll_view(*id))
    }

    fn pointer_down(&mut self, mut pointer: Pointer) -> bool {
        let now = Instant::now();
        let last = self.last_click.as_ref();
        let last = last.filter(|last| {
            last.pointer.button == pointer.button
                && last.pointer.kind == pointer.kind
                && now.duration_since(last.time) < DOUBLE_CLICK
                && last.pointer.position.distance(pointer.position) < click_distance(&pointer)
        });
        pointer.clicks = last.map_or(1, |last| last.pointer.clicks + 1);
        self.last_click = Some(Click { pointer, time: now });
        self.shows_focus = false;

        let path = self.path_at(pointer.position);
        if pointer.button == PointerButton::Left {
            let target = path.iter().rev().copied();
            let target = target.into_iter().find(|id| self.accepts_focus(*id));
            self.set_focus(target);
        }
        let event = Event::Down(pointer);
        for id in path.into_iter().rev() {
            if !self.send(id, &event) {
                continue;
            }
            self.captures.retain(|(finger, _)| *finger != pointer.id);
            if self.contains(id) {
                self.captures.push((pointer.id, id));
                self.repaint(id);
            }
            return true;
        }
        false
    }

    /// Ends what a pointer holds.
    fn release(&mut self, pointer: u64, event: &Event) -> bool {
        let Some(index) = self.captures.iter().position(|(id, _)| *id == pointer) else {
            return false;
        };
        let (_, captor) = self.captures.swap_remove(index);
        self.repaint(captor);
        self.send(captor, event);
        true
    }

    fn key(&mut self, event: &Event) -> bool {
        self.shows_focus = true;
        let target = self.focus.unwrap_or(self.root);
        if let Some(id) = self.focus {
            self.repaint(id);
        }
        if self.bubble(target, event) {
            return true;
        }
        is_tab(event).is_some_and(|is_forward| self.move_focus(is_forward))
    }

    /// The components at a point of the window that can get input, from the root to the front.
    fn path_at(&self, point: Point) -> Vec<ComponentId> {
        let is_popup_there =
            |popups: &&Popups| popups.areas.iter().any(|area| area.contains(point));
        let popup = self.popups.iter().rev().find(is_popup_there);
        let front = popup.and_then(|popups| self.find_inside(popups.owner, point));
        let Some(front) = front.or_else(|| self.find(self.root, point)) else {
            return Vec::new();
        };
        let mut path: Vec<_> = self.path(front).collect();
        path.reverse();
        let disabled = path.iter().position(|id| !self.nodes[*id].is_enabled);
        path.truncate(disabled.unwrap_or(path.len()));
        path
    }

    /// `point` counts from the corner of the parent.
    fn find(&self, id: ComponentId, point: Point) -> Option<ComponentId> {
        let node = &self.nodes[id];
        if !node.is_visible || !node.bounds.contains(point) {
            return None;
        }
        self.find_inside(id, point - node.bounds.origin().to_vec2())
    }

    /// `point` counts from the corner of the component.
    fn find_inside(&self, id: ComponentId, point: Point) -> Option<ComponentId> {
        let node = &self.nodes[id];
        let component = node.component.as_deref();
        if component.is_some_and(|component| component.covers(point, node.bounds.size())) {
            return Some(id);
        }
        let mut children = node.children.iter().rev();
        let child = children.find_map(|child| self.find(*child, point));
        child.or_else(|| {
            let is_hit = |component: &dyn Component| component.is_hit(point, node.bounds.size());
            node.component.as_deref().is_none_or(is_hit).then_some(id)
        })
    }

    fn hover(&mut self, path: Vec<ComponentId>) {
        if self.hovered == path {
            return;
        }
        let old = std::mem::replace(&mut self.hovered, path.clone());
        for id in old.iter().rev().filter(|id| !path.contains(id)) {
            self.post(*id, Event::Leave);
            self.repaint(*id);
        }
        for id in path.iter().filter(|id| !old.contains(id)) {
            self.post(*id, Event::Enter);
            self.repaint(*id);
        }
        self.settle();
    }

    /// How the mouse pointer looks right now, given its place in the window.
    pub fn cursor(&self, point: Point) -> CursorIcon {
        let front = self.captures.last().map(|(_, id)| *id);
        let front = front.or_else(|| self.hovered.last().copied());
        let node = front.and_then(|id| self.nodes.get(id).map(|node| (id, node)));
        let component = node.and_then(|(id, node)| Some((id, node.component.as_deref()?)));
        component.map_or(CursorIcon::Default, |(id, component)| {
            component.cursor(point - self.position(id).to_vec2())
        })
    }

    fn post(&mut self, id: ComponentId, event: Event) {
        self.waiting.push_back((id, event));
    }

    fn send(&mut self, id: ComponentId, event: &Event) -> bool {
        let event = event.moved(-self.position(id).to_vec2());
        self.call(id, |component, context| component.event(&event, context))
            .unwrap_or(false)
    }

    /// Offers an event to a component, then to its parent and so on.
    fn bubble(&mut self, id: ComponentId, event: &Event) -> bool {
        let path: Vec<_> = self.path(id).collect();
        path.into_iter().any(|id| self.send(id, event))
    }

    fn bubble_at(&mut self, point: Point, event: &Event) -> bool {
        let front = self.path_at(point).last().copied();
        front.is_some_and(|id| self.bubble(id, event))
    }

    /// The component that the keyboard controls.
    pub fn focus(&self) -> Option<ComponentId> {
        self.focus
    }

    pub fn set_focus(&mut self, id: Option<ComponentId>) {
        if self.focus == id || id.is_some_and(|id| !self.is_usable(id)) {
            return;
        }
        if let Some(old) = std::mem::replace(&mut self.focus, id) {
            self.post(old, Event::FocusLost);
            self.repaint(old);
        }
        if let Some(new) = id {
            self.post(new, Event::FocusGained);
            self.repaint(new);
        }
        self.settle();
    }

    fn accepts_focus(&self, id: ComponentId) -> bool {
        let component = self.nodes[id].component.as_deref();
        component.is_some_and(Component::accepts_focus)
    }

    /// Gives the keyboard to the next component, or to the one before. After the last comes the
    /// first. Returns `false` if there is none.
    pub fn move_focus(&mut self, is_forward: bool) -> bool {
        let mut order = Vec::new();
        self.collect_focusable(self.root, &mut order);
        if !is_forward {
            order.reverse();
        }
        let current = order.iter().position(|id| Some(*id) == self.focus);
        let next = current.map_or(0, |index| (index + 1) % order.len());
        let next = order.get(next).copied();
        if let Some(next) = next {
            self.shows_focus = true;
            self.set_focus(Some(next));
            self.reveal(next);
        }
        next.is_some()
    }

    fn collect_focusable(&self, id: ComponentId, order: &mut Vec<ComponentId>) {
        let node = &self.nodes[id];
        if !node.is_visible || !node.is_enabled {
            return;
        }
        if self.accepts_focus(id) {
            order.push(id);
        }
        for child in &node.children {
            self.collect_focusable(*child, order);
        }
    }

    /// Takes focus and pointers away from hidden and disabled components.
    fn drop_unusable(&mut self) {
        if self.focus.is_some_and(|id| !self.is_usable(id)) {
            self.set_focus(None);
        }
        let captures = std::mem::take(&mut self.captures);
        for (pointer, id) in captures {
            if self.is_usable(id) {
                self.captures.push((pointer, id));
            } else {
                self.post(id, Event::Cancel);
            }
        }
        let path = self.hovered.iter().copied();
        let path = path.take_while(|id| self.is_usable(*id)).collect();
        self.hover(path);
        self.settle();
    }
}

fn node<T: Component>(component: T, parent: Option<ComponentId>) -> Node {
    Node {
        component: Some(Box::new(component)),
        kind: std::any::type_name::<T>(),
        parent,
        children: Vec::new(),
        bounds: Rect::ZERO,
        opacity: 1.0,
        is_visible: true,
        is_enabled: true,
        is_animated: false,
        is_placed: true,
        is_overlay: false,
        theme: None,
    }
}
