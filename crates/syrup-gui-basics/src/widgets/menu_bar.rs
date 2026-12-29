use std::rc::Rc;

use syrup_graphics::geometry::{Point, Rect, Size};
use syrup_graphics::{Fonts, TextAlign};

use super::button::in_window;
use super::menu::{Beside, Menu, MenuItem};
use super::{line_height, text_size};
use crate::{
    AccessAction, Component, ComponentId, Context, Description, Event, Handle, KeyPress, Paint,
    PointerButton, Role, Theme, Tree,
};

type Build = dyn Fn(&mut Tree) -> Vec<MenuItem>;

/// The titles with what makes the lines of each menu.
pub(crate) type Menus = Rc<Vec<(String, Box<Build>)>>;

/// The menus of an app, such as File and Edit.
///
/// [`crate::AppWindow::menus`] puts them where the system has them. In a plugin, it is a component
/// like any other.
pub struct MenuBar {
    pub(crate) menus: Menus,
    titles: Vec<Rect>,
    hovered: Option<usize>,
    open: Option<(usize, Handle<Menu>)>,
    old_focus: Option<ComponentId>,
}

impl std::fmt::Debug for MenuBar {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let titles = self.menus.iter().map(|(title, _)| title);
        formatter.debug_list().entries(titles).finish()
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs the line with this shortcut, if there is one.
pub(crate) fn run_shortcut(menus: &Menus, press: &KeyPress, tree: &mut Tree) -> bool {
    if !crate::Shortcut::is_possible(press) {
        return false;
    }
    let pick = menus
        .iter()
        .find_map(|(_, build)| MenuItem::take_action(&mut build(tree), press));
    let is_found = pick.is_some();
    if let Some(pick) = pick {
        pick(tree);
        tree.menus_changed();
    }
    is_found
}

impl MenuBar {
    pub fn new() -> Self {
        Self {
            menus: Rc::default(),
            titles: Vec::new(),
            hovered: None,
            open: None,
            old_focus: None,
        }
    }

    /// Adds a menu. `build` makes its lines each time, so that they show what is true then. Native
    /// menu bars ask again after each choice and after [`Tree::menus_changed`].
    pub fn menu(
        mut self,
        title: impl Into<String>,
        build: impl Fn(&mut Tree) -> Vec<MenuItem> + 'static,
    ) -> Self {
        if let Some(menus) = Rc::get_mut(&mut self.menus) {
            menus.push((title.into(), Box::new(build)));
        }
        self
    }

    /// Runs the line that has this shortcut. Call it for keys that nothing else used. An
    /// [`crate::AppWindow`] does this itself.
    pub fn key(&self, press: &KeyPress, tree: &mut Tree) -> bool {
        run_shortcut(&self.menus, press, tree)
    }

    fn title_at(&self, point: Point) -> Option<usize> {
        self.titles.iter().position(|title| title.contains(point))
    }

    fn open(&mut self, index: usize, context: &mut Context<'_>) {
        self.close(context);
        let menus = Rc::clone(&self.menus);
        let Some((_, build)) = menus.get(index) else {
            return;
        };
        let items = build(context.tree);
        let corner = in_window(context, Point::ZERO).to_vec2();
        let theme = context.theme();
        self.old_focus = context.tree.focus();
        let menu = Menu::open(context.tree, items, self.titles[index] + corner, theme);
        let bar = context.handle::<Self>();
        context.tree.update(menu, |menu, _| {
            menu.around = Some(Rc::new(move |beside, tree| {
                tree.update(bar, |bar, context| bar.beside(index, beside, context));
            }));
        });
        self.open = Some((index, menu));
        context.repaint();
    }

    fn close(&mut self, context: &mut Context<'_>) {
        if let Some((_, menu)) = self.open.take() {
            context.tree.remove(menu);
            context.tree.set_focus(self.old_focus.take());
        }
    }

    /// Follows what the user does while the menu `index` is open.
    fn beside(&mut self, index: usize, beside: Beside, context: &mut Context<'_>) {
        let count = self.menus.len();
        let wanted = match beside {
            Beside::Move(point) => {
                let corner = in_window(context, Point::ZERO).to_vec2();
                self.title_at(point - corner)
            }
            Beside::Next => Some((index + 1) % count),
            Beside::Previous => Some((index + count - 1) % count),
            Beside::Closed => {
                self.open = None;
                self.hovered = None;
                context.repaint();
                None
            }
        };
        if let Some(wanted) = wanted.filter(|wanted| *wanted != index) {
            self.open(wanted, context);
        }
    }
}

impl Component for MenuBar {
    fn layout(&mut self, context: &mut Context<'_>) {
        let theme = context.theme();
        let height = context.size().height;
        let mut left = 0.0;
        self.titles.clear();
        for (title, _) in self.menus.iter() {
            let width = text_size(context.tree.fonts(), title, &theme.text).width + 20.0;
            self.titles
                .push(Rect::from_origin_size((left, 0.0), (width, height)));
            left += width;
        }
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let open = self.open.map(|(index, _)| index);
        let mut style = theme.text.clone();
        style.align = TextAlign::Center;
        for (index, (title, _)) in self.menus.iter().enumerate() {
            let area = self.titles[index];
            if open.or(self.hovered) == Some(index) {
                paint.fill_rounded(area.inset(-2.0), theme.radius, theme.colors.control);
            }
            paint.text(title, &style, area, theme.colors.text);
        }
    }

    fn measure(&self, fonts: &mut Fonts, theme: &Theme, _width: Option<f64>) -> Size {
        let titles = self.menus.iter();
        let widths = titles.map(|(title, _)| text_size(fonts, title, &theme.text).width + 20.0);
        Size::new(widths.sum(), line_height(&theme.text))
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(Role::MenuBar, "");
        for (index, ((title, _), area)) in self.menus.iter().zip(&self.titles).enumerate() {
            let mut part = Description::new(Role::MenuItem, title.as_str());
            part.is_open = Some(self.open.is_some_and(|(open, _)| open == index));
            shown = shown.part(index as u32, *area, part);
        }
        Some(shown)
    }

    fn act(&mut self, part: Option<u32>, action: &AccessAction, context: &mut Context<'_>) -> bool {
        let index = part.map(|part| part as usize);
        let Some(index) = index.filter(|index| *index < self.titles.len()) else {
            return false;
        };
        match action {
            AccessAction::Press | AccessAction::Open => self.open(index, context),
            AccessAction::Close => {
                self.close(context);
                context.repaint();
            }
            _ => return false,
        }
        true
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Move(pointer) => {
                let hovered = self.title_at(pointer.position);
                if self.hovered != hovered {
                    self.hovered = hovered;
                    context.repaint();
                }
                true
            }
            Event::Leave => {
                self.hovered = None;
                context.repaint();
                true
            }
            Event::Down(pointer) if pointer.button == PointerButton::Left => {
                let title = self.title_at(pointer.position);
                if let Some(title) = title {
                    self.open(title, context);
                }
                title.is_some()
            }
            _ => false,
        }
    }
}
