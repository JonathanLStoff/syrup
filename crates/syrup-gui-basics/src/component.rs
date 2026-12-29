use std::any::Any;
use std::rc::Rc;

use cursor_icon::CursorIcon;
use syrup_animation::{Animation, AnimationId};
use syrup_graphics::geometry::{Point, Rect, Size};
use syrup_graphics::{Color, Fonts, GraphicsContext, TextStyle};

use crate::theme::Theme;
use crate::tree::{ComponentId, Handle, Tree};
use crate::{AccessAction, Description, Event, Key, NamedKey};

/// A part of an interface. All methods run on the interface thread.
pub trait Component: Any {
    /// Runs once, when the component is in a tree. Add children here.
    fn attached(&mut self, context: &mut Context<'_>) {
        let _ = context;
    }

    /// Places the children. Runs after each change of size.
    fn layout(&mut self, context: &mut Context<'_>) {
        if let Some(content) = self.content() {
            let area = context.size().to_rect();
            context.tree.set_bounds(content, area);
        }
    }

    /// The child that fills this component and decides how large it wants to be. A component that
    /// is made of others returns its panel here.
    fn content(&self) -> Option<ComponentId> {
        None
    }

    /// Draws the component below its children.
    fn paint(&mut self, paint: &mut Paint<'_>) {
        let _ = paint;
    }

    /// Draws over the children.
    fn paint_over(&mut self, paint: &mut Paint<'_>) {
        let _ = paint;
    }

    /// The size the component wants. `width` is the space it has, if that is known.
    fn measure(&self, fonts: &mut Fonts, theme: &Theme, width: Option<f64>) -> Size {
        let _ = (fonts, theme, width);
        Size::ZERO
    }

    /// Reacts to an event. The parent gets pointer and key events that return `false`.
    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        let _ = (event, context);
        false
    }

    /// Whether the pointer hits the component at a point inside of its bounds. Children are asked
    /// first, so `false` lets the pointer through to what is behind.
    fn is_hit(&self, point: Point, size: Size) -> bool {
        let _ = (point, size);
        true
    }

    /// Whether the component takes the pointer before its children do, for example where it draws
    /// over them.
    fn covers(&self, point: Point, size: Size) -> bool {
        let _ = (point, size);
        false
    }

    /// Describes the component to screen readers. `None` puts its children in its place.
    fn describe(&self, size: Size, theme: &Theme) -> Option<Description> {
        let _ = (size, theme);
        None
    }

    /// Does what a screen reader asks for, with the component or one of the parts it described.
    /// Returns whether it did.
    fn act(&mut self, part: Option<u32>, action: &AccessAction, context: &mut Context<'_>) -> bool {
        let _ = (part, action, context);
        false
    }

    /// Whether the component uses [`Event::Drag`]. A finger that moves on any other component
    /// scrolls the view around it.
    fn drags(&self) -> bool {
        true
    }

    /// Whether the keyboard can control the component.
    fn accepts_focus(&self) -> bool {
        false
    }

    /// How the mouse pointer looks at a point.
    fn cursor(&self, point: Point) -> CursorIcon {
        let _ = point;
        CursorIcon::Default
    }
}

/// What a component can do while it handles an event.
///
/// The component itself is not in the tree during that time.
#[derive(Debug)]
pub struct Context<'a> {
    pub tree: &'a mut Tree,
    pub(crate) id: ComponentId,
}

impl Context<'_> {
    pub fn id(&self) -> ComponentId {
        self.id
    }

    /// A handle to the component itself, for closures that run later.
    pub fn handle<T: Component>(&self) -> Handle<T> {
        Handle::new(self.id)
    }

    pub fn theme(&self) -> Rc<Theme> {
        self.tree.theme(self.id)
    }

    pub fn size(&self) -> Size {
        self.tree.bounds(self.id).size()
    }

    pub fn repaint(&mut self) {
        self.tree.repaint(self.id);
    }

    /// Call this when [`Component::measure`] has a new answer.
    pub fn size_changed(&mut self) {
        self.tree.size_changed(self.id);
    }

    /// Adds a child in front of the others.
    pub fn add<T: Component>(&mut self, child: T) -> Handle<T> {
        self.tree.add(self.id, child)
    }

    pub fn focus(&mut self) {
        self.tree.set_focus(Some(self.id));
    }

    pub fn is_focused(&self) -> bool {
        self.tree.focus() == Some(self.id)
    }

    /// Changes this component with each picture on the screen, until the animation ends.
    pub fn animate<T: Component>(
        &mut self,
        animation: Animation,
        step: impl FnMut(&mut T, f64, &mut Context<'_>) + 'static,
    ) -> AnimationId {
        self.tree.animate(self.handle::<T>(), animation, step)
    }

    /// Whether the component gets an [`Event::Frame`] for each picture on the screen.
    pub fn set_animated(&mut self, is_animated: bool) {
        self.tree.set_animated(self.id, is_animated);
    }
}

/// Draws a component. The top left corner is at 0, 0.
pub struct Paint<'a> {
    pub graphics: &'a mut dyn GraphicsContext,
    pub fonts: &'a mut Fonts,
    pub theme: &'a Theme,
    pub size: Size,
    pub is_enabled: bool,
    /// Whether the mouse is over the component or its children.
    pub is_hovered: bool,
    /// Whether a button or a finger holds the component.
    pub is_pressed: bool,
    pub is_focused: bool,
    /// Whether to draw a frame around the focused component. False while the mouse is in use.
    pub shows_focus: bool,
}

impl Paint<'_> {
    pub fn bounds(&self) -> Rect {
        self.size.to_rect()
    }

    /// Draws a line of text in the middle of an area, in the alignment of the style. Text that is
    /// too long ends with an ellipsis.
    pub fn text(&mut self, text: &str, style: &TextStyle, area: Rect, color: Color) {
        crate::theme::draw_text(self, text, style, area, color);
    }
}

impl std::fmt::Debug for Paint<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Paint")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

pub(crate) fn is_tab(event: &Event) -> Option<bool> {
    match event {
        Event::KeyDown(press) if press.key == Key::Named(NamedKey::Tab) => {
            let others = !crate::Modifiers::SHIFT;
            let is_plain = !press.modifiers.intersects(others);
            is_plain.then(|| !press.modifiers.contains(crate::Modifiers::SHIFT))
        }
        _ => None,
    }
}
