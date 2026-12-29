use syrup_graphics::Fonts;
use syrup_graphics::geometry::Size;

use super::button::in_window;
use super::menu::{Menu, MenuItem};
use super::{control_size, is_enter};
use crate::{
    AccessAction, Component, Context, Description, Event, Key, NamedKey, Paint, PointerButton,
    Role, Theme, Value,
};

type Change = dyn FnMut(usize, &mut Context<'_>);

/// Shows one of several choices and opens a menu with all of them.
///
/// The choices are the steps of its [`Value`].
pub struct ComboBox {
    value: Box<dyn Value>,
    shown: usize,
    change: Option<Box<Change>>,
}

impl std::fmt::Debug for ComboBox {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ComboBox")
            .field("choice", &self.choice())
            .finish_non_exhaustive()
    }
}

impl ComboBox {
    pub fn new(value: impl Value) -> Self {
        let mut combo_box = Self {
            value: Box::new(value),
            shown: 0,
            change: None,
        };
        combo_box.shown = combo_box.choice();
        combo_box
    }

    /// Runs after the user made a choice, with its number from 0.
    pub fn on_change(mut self, change: impl FnMut(usize, &mut Context<'_>) + 'static) -> Self {
        self.change = Some(Box::new(change));
        self
    }

    pub fn choice(&self) -> usize {
        (self.value.position() * f64::from(self.last())).round() as usize
    }

    fn last(&self) -> u32 {
        self.value.steps().unwrap_or(1).max(1)
    }

    fn text(&self, choice: usize) -> String {
        self.value.text(choice as f64 / f64::from(self.last()))
    }

    fn choose(&mut self, choice: usize, context: &mut Context<'_>) {
        if choice == self.choice() {
            return;
        }
        self.value.begin();
        self.value
            .set_position(choice as f64 / f64::from(self.last()));
        self.value.end();
        context.repaint();
        if let Some(change) = &mut self.change {
            change(choice, context);
        }
    }

    fn open(&mut self, context: &mut Context<'_>) {
        let choice = self.choice();
        let combo_box = context.handle::<Self>();
        let items = (0..=self.last() as usize)
            .map(|index| {
                let item = MenuItem::new(self.text(index)).chosen(index == choice);
                item.on_pick(move |tree| {
                    tree.update(combo_box, |combo_box, context| {
                        combo_box.choose(index, context);
                    });
                })
            })
            .collect();
        let theme = context.theme();
        let at = in_window(context, syrup_graphics::geometry::Point::ZERO);
        let anchor = context.size().to_rect() + at.to_vec2();
        let menu = Menu::open(context.tree, items, anchor, theme);
        context.tree.update(menu, Menu::start_at_choice);
    }
}

impl Component for ComboBox {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        self.shown = self.choice();
        let text = self.text(self.shown);
        paint.theme.look.combo_box(paint, &text);
    }

    fn measure(&self, fonts: &mut Fonts, theme: &Theme, _width: Option<f64>) -> Size {
        let choices = (0..=self.last() as usize).map(|index| self.text(index));
        let sizes = choices.map(|text| control_size(fonts, &text, theme));
        let size = sizes.fold(Size::ZERO, Size::max);
        Size::new(size.width + 34.0, size.height)
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Frame(_) => {
                if self.shown != self.choice() {
                    context.repaint();
                }
                true
            }
            Event::Down(pointer) => match pointer.button {
                PointerButton::Left => true,
                PointerButton::Right => {
                    let at = in_window(context, pointer.position);
                    self.value.show_menu(at)
                }
                _ => false,
            },
            Event::Up(pointer) => {
                if pointer.button == PointerButton::Left
                    && context.size().to_rect().contains(pointer.position)
                {
                    self.open(context);
                }
                true
            }
            Event::KeyDown(press) if is_enter(press) => {
                self.open(context);
                true
            }
            Event::KeyDown(press) if press.modifiers.is_empty() => {
                let choice = match press.key {
                    Key::Named(NamedKey::ArrowDown) => self.choice() + 1,
                    Key::Named(NamedKey::ArrowUp) => self.choice().saturating_sub(1),
                    _ => return false,
                };
                self.choose(choice.min(self.last() as usize), context);
                true
            }
            _ => false,
        }
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(Role::ComboBox, self.value.name());
        shown.is_open = Some(false);
        Some(shown.value(self.text(self.choice())))
    }

    fn act(
        &mut self,
        _part: Option<u32>,
        action: &AccessAction,
        context: &mut Context<'_>,
    ) -> bool {
        match action {
            AccessAction::Press | AccessAction::Open => self.open(context),
            AccessAction::Increase => {
                self.choose((self.choice() + 1).min(self.last() as usize), context);
            }
            AccessAction::Decrease => self.choose(self.choice().saturating_sub(1), context),
            _ => return false,
        }
        true
    }

    fn drags(&self) -> bool {
        false
    }

    fn accepts_focus(&self) -> bool {
        true
    }
}
