use std::rc::Rc;

use syrup_graphics::geometry::{Arc, BezPath, Cap, Line, Point, Rect, RoundedRect, Shape, Stroke};
use syrup_graphics::{Color, Fonts, Text, TextAlign, TextStyle};

use crate::{Paint, Row};

/// How widgets look. Children use the theme of their parent, unless [`crate::Tree::set_theme`]
/// gave them their own.
#[derive(Clone)]
pub struct Theme {
    pub colors: Colors,
    pub text: TextStyle,
    /// How round the corners are, in points.
    pub radius: f64,
    /// Whether controls are large enough for fingers.
    pub is_touch: bool,
    /// Draws the widgets.
    pub look: Rc<dyn Look>,
}

impl std::fmt::Debug for Theme {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Theme")
            .field("colors", &self.colors)
            .finish_non_exhaustive()
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    pub fn dark() -> Self {
        Self::new(Colors {
            background: Color::from_rgb8(24, 24, 27),
            surface: Color::from_rgb8(39, 39, 42),
            control: Color::from_rgb8(63, 63, 70),
            border: Color::from_rgb8(113, 113, 122),
            text: Color::from_rgb8(244, 244, 245),
            weak_text: Color::from_rgb8(161, 161, 170),
            accent: Color::from_rgb8(245, 158, 11),
            on_accent: Color::from_rgb8(24, 24, 27),
        })
    }

    pub fn light() -> Self {
        Self::new(Colors {
            background: Color::from_rgb8(244, 244, 245),
            surface: Color::from_rgb8(255, 255, 255),
            control: Color::from_rgb8(212, 212, 216),
            border: Color::from_rgb8(113, 113, 122),
            text: Color::from_rgb8(24, 24, 27),
            weak_text: Color::from_rgb8(82, 82, 91),
            accent: Color::from_rgb8(180, 83, 9),
            on_accent: Color::from_rgb8(255, 255, 255),
        })
    }

    pub fn new(colors: Colors) -> Self {
        Self {
            colors,
            text: TextStyle::default(),
            radius: 4.0,
            is_touch: false,
            look: Rc::new(StandardLook),
        }
    }

    /// Makes the text and the controls larger on phones and tablets, so that fingers hit them.
    /// Changes nothing on other systems. Use it in windows with a layout for small screens.
    pub fn for_touch(mut self) -> Self {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            self.text.size *= 1.15;
            self.radius *= 1.5;
            self.is_touch = true;
        }
        self
    }

    /// Draws the widgets in another way.
    pub fn with_look(mut self, look: impl Look) -> Self {
        self.look = Rc::new(look);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// Behind everything.
    pub background: Color,
    /// Menus, text fields and panels.
    pub surface: Color,
    /// Buttons and the empty part of sliders.
    pub control: Color,
    pub border: Color,
    pub text: Color,
    pub weak_text: Color,
    /// Marks values, selections and the focus.
    pub accent: Color,
    /// Text on the accent color.
    pub on_accent: Color,
}

/// Which way a slider moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderShape {
    Knob,
    Horizontal,
    Vertical,
}

/// What a slider shows.
#[derive(Clone, Copy, Debug)]
pub struct SliderState<'a> {
    pub shape: SliderShape,
    /// From 0 to 1.
    pub value: f64,
    /// Where the colored part starts, from 0 to 1.
    pub origin: f64,
    /// Where to draw the knob or the track.
    pub control: Rect,
    /// Where to draw the text. It is empty while the user types a value.
    pub readout: Rect,
    pub text: &'a str,
}

/// One line of a menu.
#[derive(Clone, Copy, Debug)]
pub struct MenuLine<'a> {
    pub area: Rect,
    pub text: &'a str,
    /// Empty if there is none.
    pub shortcut: &'a str,
    pub has_submenu: bool,
    pub is_chosen: bool,
    pub is_highlighted: bool,
    pub is_enabled: bool,
}

/// Draws the widgets of a [`Theme`]. Each method can be replaced alone, and the others keep the
/// standard drawing.
pub trait Look: 'static {
    fn label(&self, paint: &mut Paint<'_>, text: &str, style: &TextStyle, color: Color) {
        let bounds = paint.bounds();
        draw_text(paint, text, style, bounds, color);
    }

    fn button(&self, paint: &mut Paint<'_>, text: &str) {
        let theme = paint.theme;
        let bounds = paint.bounds();
        let color = held(paint, theme.colors.control);
        paint.fill_rounded(bounds, theme.radius, color);
        draw_centered(paint, text, bounds, theme.colors.text);
        self.focus(paint, bounds);
    }

    /// Something that is on or off.
    fn toggle(&self, paint: &mut Paint<'_>, text: &str, is_on: bool) {
        let colors = paint.theme.colors;
        let bounds = paint.bounds();
        let height = f64::from(paint.theme.text.size) + 4.0;
        let track = Rect::new(0.0, 0.0, height * 1.8, height);
        let track = track + Point::new(1.0, (bounds.height() - height) / 2.0).to_vec2();
        let color = held(paint, if is_on { colors.accent } else { colors.control });
        paint.fill_rounded(track, height / 2.0, color);
        let inner = track.inset(-3.0);
        let left = if is_on {
            inner.x1 - inner.height()
        } else {
            inner.x0
        };
        let thumb = Rect::new(left, inner.y0, left + inner.height(), inner.y1);
        let color = if is_on { colors.on_accent } else { colors.text };
        paint.fill_rounded(thumb, inner.height() / 2.0, color);
        let area = Rect::new(track.x1 + 8.0, 0.0, bounds.x1, bounds.y1);
        let style = paint.theme.text.clone();
        draw_text(paint, text, &style, area, colors.text);
        self.focus(paint, bounds);
    }

    fn slider(&self, paint: &mut Paint<'_>, state: &SliderState<'_>) {
        match state.shape {
            SliderShape::Knob => draw_knob(paint, state),
            SliderShape::Horizontal | SliderShape::Vertical => draw_track(paint, state),
        }
        let color = paint.theme.colors.text;
        draw_centered(paint, state.text, state.readout, color);
        self.focus(paint, paint.bounds());
    }

    /// A box that shows the current choice and opens a menu.
    fn combo_box(&self, paint: &mut Paint<'_>, text: &str) {
        let theme = paint.theme;
        let bounds = paint.bounds();
        let color = held(paint, theme.colors.control);
        paint.fill_rounded(bounds, theme.radius, color);
        let area = Rect::new(10.0, 0.0, (bounds.x1 - 24.0).max(10.0), bounds.y1);
        draw_text(paint, text, &theme.text, area, theme.colors.text);
        let middle = Point::new(bounds.x1 - 13.0, bounds.center().y);
        let mut arrow = BezPath::new();
        arrow.move_to(middle + (-4.0, -2.0));
        arrow.line_to(middle + (0.0, 2.0));
        arrow.line_to(middle + (4.0, -2.0));
        paint.stroke(&arrow, 1.5, theme.colors.weak_text);
        self.focus(paint, bounds);
    }

    /// The background of a menu or another area in front of the rest.
    fn popup(&self, paint: &mut Paint<'_>, area: Rect) {
        let theme = paint.theme;
        let shadow = Color::from_rgba8(0, 0, 0, 110);
        paint.graphics.shadow(
            area + Point::new(0.0, 3.0).to_vec2(),
            theme.radius,
            8.0,
            shadow,
        );
        paint.fill_rounded(area, theme.radius, theme.colors.surface);
        paint.frame(area, theme.radius, theme.colors.control);
    }

    fn menu_line(&self, paint: &mut Paint<'_>, line: &MenuLine<'_>) {
        let theme = paint.theme;
        let mut color = theme.colors.text;
        if line.is_highlighted {
            paint.fill_rounded(line.area, theme.radius, theme.colors.accent);
            color = theme.colors.on_accent;
        }
        if !line.is_enabled {
            color = theme.colors.weak_text.multiply_alpha(0.6);
        }
        if line.is_chosen {
            let middle = Point::new(line.area.x0 + 11.0, line.area.center().y);
            let mut check = BezPath::new();
            check.move_to(middle + (-4.0, 0.0));
            check.line_to(middle + (-1.0, 3.0));
            check.line_to(middle + (4.0, -3.5));
            paint.stroke(&check, 1.5, color);
        }
        let area = Rect::new(
            line.area.x0 + 22.0,
            line.area.y0,
            line.area.x1,
            line.area.y1,
        );
        draw_text(paint, line.text, &theme.text, area, color);
        if line.has_submenu {
            let middle = Point::new(line.area.x1 - 10.0, line.area.center().y);
            let mut arrow = BezPath::new();
            arrow.move_to(middle + (-2.0, -4.0));
            arrow.line_to(middle + (2.0, 0.0));
            arrow.line_to(middle + (-2.0, 4.0));
            paint.stroke(&arrow, 1.5, color);
        } else if !line.shortcut.is_empty() {
            let mut style = theme.text.clone();
            style.align = TextAlign::End;
            let area = area.inset((0.0, 0.0, -10.0, 0.0));
            draw_text(
                paint,
                line.shortcut,
                &style,
                area,
                color.multiply_alpha(0.7),
            );
        }
    }

    fn menu_separator(&self, paint: &mut Paint<'_>, area: Rect) {
        let middle = area.center().y;
        let line = Rect::new(area.x0 + 6.0, middle - 0.5, area.x1 - 6.0, middle + 0.5);
        let color = paint.theme.colors.control;
        paint.graphics.fill_rect(line, &color.into());
    }

    fn menu_heading(&self, paint: &mut Paint<'_>, area: Rect, text: &str) {
        let theme = paint.theme;
        let mut style = theme.text.clone();
        style.size *= 0.85;
        let area = area.inset((-8.0, 0.0));
        draw_text(paint, text, &style, area, theme.colors.weak_text);
    }

    /// The box around text that can be edited.
    fn text_field(&self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let bounds = paint.bounds();
        paint.fill_rounded(bounds, theme.radius, theme.colors.surface);
        let color = if paint.is_focused {
            theme.colors.accent
        } else {
            theme.colors.border
        };
        paint.frame(bounds, theme.radius, color);
    }

    /// The background of a row in a list.
    fn row(&self, paint: &mut Paint<'_>, row: &Row) {
        let theme = paint.theme;
        let area = row.area.inset((-2.0, 0.0));
        if row.is_selected {
            let strength = if paint.is_focused { 0.4 } else { 0.22 };
            let color = theme.colors.accent.multiply_alpha(strength);
            paint.fill_rounded(area, theme.radius, color);
        } else if row.is_hovered {
            let color = theme.colors.control.multiply_alpha(0.5);
            paint.fill_rounded(area, theme.radius, color);
        }
        if row.is_current && paint.shows_focus {
            paint.frame(area, theme.radius, theme.colors.accent);
        }
    }

    /// The text of a row, of a cell, or of a node.
    fn row_text(&self, paint: &mut Paint<'_>, row: &Row, text: &str) {
        let theme = paint.theme;
        let area = row.area.inset((-8.0, 0.0));
        draw_text(paint, text, &theme.text, area, theme.colors.text);
    }

    /// The arrow that opens and closes a node.
    fn tree_arrow(&self, paint: &mut Paint<'_>, area: Rect, is_open: bool) {
        let center = area.center() + (2.0, 0.0);
        let points = if is_open {
            [(-4.0, -2.0), (0.0, 2.0), (4.0, -2.0)]
        } else {
            [(-2.0, -4.0), (2.0, 0.0), (-2.0, 4.0)]
        };
        let mut arrow = BezPath::new();
        arrow.move_to(center + points[0]);
        arrow.line_to(center + points[1]);
        arrow.line_to(center + points[2]);
        paint.stroke(&arrow, 1.5, paint.theme.colors.weak_text);
    }

    /// The title of a column. `sorted` tells whether the rows ascend in it.
    fn column_title(&self, paint: &mut Paint<'_>, area: Rect, title: &str, sorted: Option<bool>) {
        let theme = paint.theme;
        let mut style = theme.text.clone();
        style.weight = 600.0;
        let mut space = area.inset((-8.0, 0.0));
        if let Some(is_ascending) = sorted {
            space.x1 = (space.x1 - 12.0).max(space.x0);
            let center = Point::new(area.x1 - 13.0, area.center().y);
            let up = if is_ascending { 1.0 } else { -1.0 };
            let mut arrow = BezPath::new();
            arrow.move_to(center + (-3.5, 2.0 * up));
            arrow.line_to(center + (0.0, -2.0 * up));
            arrow.line_to(center + (3.5, 2.0 * up));
            paint.stroke(&arrow, 1.5, theme.colors.accent);
        }
        draw_text(paint, title, &style, space, theme.colors.weak_text);
        let edge = Rect::new(area.x1 - 1.0, area.y0 + 6.0, area.x1, area.y1 - 6.0);
        paint.fill_rounded(edge, 0.0, theme.colors.control);
        let line = Rect::new(area.x0, area.y1 - 1.0, area.x1, area.y1);
        paint.fill_rounded(line, 0.0, theme.colors.control);
    }

    fn scroll_bar(&self, paint: &mut Paint<'_>, thumb: Rect, is_held: bool) {
        let colors = paint.theme.colors;
        let mut thumb = thumb.inset(-2.0);
        if paint.theme.is_touch {
            if thumb.width() < thumb.height() {
                thumb.x0 = thumb.x1 - 3.0;
            } else {
                thumb.y0 = thumb.y1 - 3.0;
            }
        }
        let color = if is_held { colors.text } else { colors.border };
        let radius = thumb.width().min(thumb.height()) / 2.0;
        paint.fill_rounded(thumb, radius, color.multiply_alpha(0.7));
    }

    fn piano_key(&self, paint: &mut Paint<'_>, area: Rect, note: u8, is_down: bool) {
        let colors = paint.theme.colors;
        let is_black = matches!(note % 12, 1 | 3 | 6 | 8 | 10);
        let ivory = Color::from_rgb8(236, 236, 238);
        let ebony = Color::from_rgb8(24, 24, 27);
        let color = match (is_down, is_black) {
            (true, _) => colors.accent,
            (false, true) => ebony,
            (false, false) => ivory,
        };
        let shape = Rect::new(area.x0 + 0.5, area.y0 - 4.0, area.x1 - 0.5, area.y1);
        paint.graphics.save();
        paint.graphics.clip_rect(area);
        paint.fill_rounded(shape, 2.5, color);
        paint.graphics.restore();
        if note.is_multiple_of(12) && area.width() >= 14.0 {
            let mut style = paint.theme.text.clone();
            style.size = (area.width() * 0.45).clamp(7.0, 11.0) as f32;
            style.align = TextAlign::Center;
            let line = Rect::new(area.x0, area.y1 - 16.0, area.x1, area.y1 - 2.0);
            let octave = i32::from(note / 12) - 1;
            draw_text(paint, &format!("C{octave}"), &style, line, ebony);
        }
    }

    /// Shows which component the keyboard controls.
    fn focus(&self, paint: &mut Paint<'_>, area: Rect) {
        if paint.shows_focus {
            paint.frame(area, paint.theme.radius, paint.theme.colors.accent);
        }
    }
}

/// The drawing that comes with SYRUP.
#[derive(Clone, Copy, Debug)]
pub struct StandardLook;

impl Look for StandardLook {}

impl Paint<'_> {
    /// A color as this component shows it. Disabled components are paler.
    pub fn tone(&self, color: Color) -> Color {
        if self.is_enabled {
            color
        } else {
            color.multiply_alpha(0.4)
        }
    }

    pub fn fill_rounded(&mut self, area: Rect, radius: f64, color: Color) {
        let path = RoundedRect::from_rect(area, radius).to_path(0.05);
        let color = self.tone(color);
        self.graphics
            .fill(&path, syrup_graphics::Fill::NonZero, &color.into());
    }

    /// Draws a line of one point just inside of an area.
    pub fn frame(&mut self, area: Rect, radius: f64, color: Color) {
        let path = RoundedRect::from_rect(area.inset(-0.5), radius).to_path(0.05);
        self.stroke(&path, 1.0, color);
    }

    pub fn stroke(&mut self, path: &BezPath, width: f64, color: Color) {
        let stroke = Stroke::new(width).with_caps(Cap::Round);
        let color = self.tone(color);
        self.graphics.stroke(path, &stroke, &color.into());
    }
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    let mix = |index: usize| {
        let (from, to) = (from.components[index], to.components[index]);
        from + (to - from) * amount
    };
    Color::new([mix(0), mix(1), mix(2), mix(3)])
}

/// Makes a color stand out while the pointer is over the component or holds it.
fn held(paint: &Paint<'_>, color: Color) -> Color {
    let amount = match (paint.is_enabled, paint.is_pressed, paint.is_hovered) {
        (false, _, _) | (_, false, false) => 0.0,
        (_, true, _) => 0.25,
        (_, _, true) => 0.12,
    };
    mix(color, paint.theme.colors.text, amount)
}

/// Draws one line in the vertical middle of an area. Text that does not fit is cut off.
/// Lays out text, and ends it with an ellipsis if it is too long.
fn fitting(fonts: &mut Fonts, text: &str, style: &TextStyle, width: f64) -> Text {
    let whole = fonts.text(text, style, None);
    if whole.size().width <= width + 0.5 {
        return whole;
    }
    let ends: Vec<_> = text.char_indices().map(|(index, _)| index).collect();
    let shorten = |fonts: &mut Fonts, count: usize| {
        let text = format!("{}\u{2026}", text[..ends[count]].trim_end());
        fonts.text(&text, style, None)
    };
    let (mut fits, mut too_long) = (0, ends.len());
    while too_long - fits > 1 {
        let middle = (fits + too_long) / 2;
        if shorten(fonts, middle).size().width <= width {
            fits = middle;
        } else {
            too_long = middle;
        }
    }
    shorten(fonts, fits)
}

pub(crate) fn draw_text(
    paint: &mut Paint<'_>,
    text: &str,
    style: &TextStyle,
    area: Rect,
    color: Color,
) {
    if text.is_empty() || area.is_zero_area() {
        return;
    }
    let text = fitting(paint.fonts, text, style, area.width());
    let space = area.width() - text.size().width;
    let left = match style.align {
        TextAlign::Center => space.max(0.0) / 2.0,
        TextAlign::End | TextAlign::Right => space.max(0.0),
        TextAlign::Start | TextAlign::Left | TextAlign::Justify => 0.0,
    };
    draw_line(paint, &text, area, left, color);
}

fn draw_centered(paint: &mut Paint<'_>, text: &str, area: Rect, color: Color) {
    let mut style = paint.theme.text.clone();
    style.align = TextAlign::Center;
    style.has_even_digits = true;
    draw_text(paint, text, &style, area, color);
}

fn draw_line(paint: &mut Paint<'_>, text: &Text, area: Rect, left: f64, color: Color) {
    let top = (area.height() - text.size().height) / 2.0;
    let at = Point::new(area.x0 + left, area.y0 + top);
    let color = paint.tone(color);
    paint.graphics.save();
    paint.graphics.clip_rect(area);
    paint.graphics.text(text, at, &color.into());
    paint.graphics.restore();
}

fn draw_knob(paint: &mut Paint<'_>, state: &SliderState<'_>) {
    const START: f64 = 0.75 * std::f64::consts::PI;
    const SWEEP: f64 = 1.5 * std::f64::consts::PI;
    let colors = paint.theme.colors;
    let size = state.control.width().min(state.control.height());
    let width = (size * 0.07).clamp(2.0, 8.0);
    let radius = (size - width) / 2.0 - 1.0;
    if radius <= width {
        return;
    }
    let center = state.control.center();
    let arc = |from: f64, to: f64| {
        let start = START + SWEEP * from;
        Arc::new(center, (radius, radius), start, SWEEP * (to - from), 0.0).to_path(0.05)
    };
    paint.stroke(&arc(0.0, 1.0), width, colors.control);
    let (low, high) = (state.value.min(state.origin), state.value.max(state.origin));
    if high > low {
        let color = held(paint, colors.accent);
        paint.stroke(&arc(low, high), width, color);
    }
    let body = Rect::from_center_size(center, (radius * 1.45, radius * 1.45));
    let color = held(paint, mix(colors.surface, colors.control, 0.5));
    paint.fill_rounded(body, body.width() / 2.0, color);
    let (sin, cos) = (START + SWEEP * state.value).sin_cos();
    let at = |distance: f64| center + (cos * distance * radius, sin * distance * radius);
    let pointer = Line::new(at(0.32), at(0.6)).to_path(0.05);
    paint.stroke(&pointer, width * 0.7, colors.text);
}

fn draw_track(paint: &mut Paint<'_>, state: &SliderState<'_>) {
    const WIDTH: f64 = 4.0;
    let colors = paint.theme.colors;
    let path = state.track();
    let bar = |from: f64, to: f64| {
        let (from, to) = (along(path, from), along(path, to));
        Rect::from_points(from, to).inset(WIDTH / 2.0)
    };
    paint.fill_rounded(bar(0.0, 1.0), WIDTH / 2.0, colors.control);
    if state.value != state.origin {
        let color = held(paint, colors.accent);
        paint.fill_rounded(bar(state.origin, state.value), WIDTH / 2.0, color);
    }
    let thumb = Rect::from_center_size(along(path, state.value), (14.0, 14.0));
    paint.fill_rounded(thumb, 7.0, colors.text);
}

fn along(line: Line, position: f64) -> Point {
    line.p0.lerp(line.p1, position)
}

impl SliderState<'_> {
    /// The line that the thumb of a straight slider moves on, from 0 to 1.
    pub fn track(&self) -> Line {
        const MARGIN: f64 = 8.0;
        let (area, center) = (self.control, self.control.center());
        match self.shape {
            SliderShape::Vertical => {
                Line::new((center.x, area.y1 - MARGIN), (center.x, area.y0 + MARGIN))
            }
            _ => Line::new((area.x0 + MARGIN, center.y), (area.x1 - MARGIN, center.y)),
        }
    }
}
