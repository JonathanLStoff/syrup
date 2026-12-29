use syrup_graphics::geometry::{Point, Size};
use syrup_graphics::{Fonts, TextAlign};

use super::text_size;
use crate::{Component, Context, Description, Paint, Role, Theme};

/// Text that only shows something. It lets the pointer through.
#[derive(Clone, Debug)]
pub struct Label {
    text: String,
    align: TextAlign,
    size: f32,
    weight: f32,
    is_weak: bool,
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            align: TextAlign::Start,
            size: 1.0,
            weight: 400.0,
            is_weak: false,
        }
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Makes the text larger than the text of the theme by a factor.
    pub fn scaled(mut self, factor: f32) -> Self {
        self.size = factor;
        self
    }

    /// From 100 for thin to 900 for black.
    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Uses the paler text color.
    pub fn weak(mut self) -> Self {
        self.is_weak = true;
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, context: &mut Context<'_>) {
        let text = text.into();
        if self.text != text {
            self.text = text;
            context.repaint();
            context.size_changed();
        }
    }

    fn style(&self, theme: &Theme) -> syrup_graphics::TextStyle {
        let mut style = theme.text.clone();
        style.align = self.align;
        style.size *= self.size;
        style.weight = self.weight;
        style.has_even_digits = true;
        style
    }
}

impl Component for Label {
    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let color = if self.is_weak {
            theme.colors.weak_text
        } else {
            theme.colors.text
        };
        let style = self.style(theme);
        theme.look.label(paint, &self.text, &style, color);
    }

    fn measure(&self, fonts: &mut Fonts, theme: &Theme, _width: Option<f64>) -> Size {
        text_size(fonts, &self.text, &self.style(theme))
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Label, self.text.as_str()))
    }

    fn is_hit(&self, _point: Point, _size: Size) -> bool {
        false
    }
}
