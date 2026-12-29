use std::ops::Range;

use syrup_graphics::geometry::{Point, Rect, Size};
use syrup_graphics::{Caret, Fonts, Step, Text};
use unicode_segmentation::UnicodeSegmentation;

use super::{is_enter, line_height};
use crate::{
    AccessAction, Component, Context, CursorIcon, Description, Event, Key, KeyPress, Modifiers,
    NamedKey, Paint, PointerButton, Role, Theme, clipboard,
};

const PADDING: f64 = 6.0;
const MOST_UNDO: usize = 200;

type Finish = dyn FnMut(Option<&str>, &mut Context<'_>);
type Change = dyn FnMut(&str, &mut Context<'_>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    text: String,
    anchor: usize,
    caret: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Typing,
    Deleting,
    Other,
}

/// One line of text that the user can edit.
pub struct TextField {
    text: String,
    /// The other end of the selection, in bytes.
    anchor: usize,
    caret: usize,
    /// The caret as it is seen, which is more exact where text changes its direction.
    seen: Option<Caret>,
    layout: Option<Text>,
    has_numbers: bool,
    scrolled: f64,
    is_centered: bool,
    hint: String,
    is_selecting: bool,
    undo: Vec<State>,
    redo: Vec<State>,
    last_edit: Option<Edit>,
    finish: Option<Box<Finish>>,
    change: Option<Box<Change>>,
}

impl std::fmt::Debug for TextField {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TextField")
            .field("selection", &self.selection())
            .finish_non_exhaustive()
    }
}

impl TextField {
    pub fn new(text: impl Into<String>) -> Self {
        let text = one_line(&text.into());
        Self {
            anchor: text.len(),
            caret: text.len(),
            text,
            seen: None,
            layout: None,
            has_numbers: false,
            scrolled: 0.0,
            is_centered: false,
            hint: String::new(),
            is_selecting: false,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: None,
            finish: None,
            change: None,
        }
    }

    /// Shows a pale text while the field is empty.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn centered(mut self) -> Self {
        self.is_centered = true;
        self
    }

    /// Runs after each change by the user.
    pub fn on_change(mut self, change: impl FnMut(&str, &mut Context<'_>) + 'static) -> Self {
        self.change = Some(Box::new(change));
        self
    }

    /// Says that the text is a number, so that phones and tablets open with those keys.
    pub fn numbers(mut self) -> Self {
        self.has_numbers = true;
        self
    }

    #[cfg(all(feature = "window", target_os = "ios"))]
    pub(crate) fn has_numbers(&self) -> bool {
        self.has_numbers
    }

    /// Runs with the text after Enter or when the keyboard goes elsewhere, and with `None` after
    /// Escape.
    pub fn on_finish(
        mut self,
        finish: impl FnMut(Option<&str>, &mut Context<'_>) + 'static,
    ) -> Self {
        self.finish = Some(Box::new(finish));
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str, context: &mut Context<'_>) {
        let text = one_line(text);
        if self.text != text {
            self.undo.clear();
            self.redo.clear();
            let end = text.len();
            self.show(
                State {
                    text,
                    anchor: end,
                    caret: end,
                },
                context,
            );
        }
    }

    pub fn select_all(&mut self, context: &mut Context<'_>) {
        self.select(0, self.text.len(), context);
    }

    /// The selected part of the text, in bytes.
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn select(&mut self, anchor: usize, caret: usize, context: &mut Context<'_>) {
        self.anchor = anchor;
        self.caret = caret;
        self.seen = None;
        self.last_edit = None;
        self.follow(context);
    }

    fn show(&mut self, state: State, context: &mut Context<'_>) {
        self.text = state.text;
        self.layout = None;
        self.select(state.anchor, state.caret, context);
    }

    fn state(&self) -> State {
        State {
            text: self.text.clone(),
            anchor: self.anchor,
            caret: self.caret,
        }
    }

    fn layout(&mut self, fonts: &mut Fonts, theme: &Theme) -> &Text {
        self.layout
            .get_or_insert_with(|| fonts.text(&self.text, &theme.text, None))
    }

    /// Where the text begins, from the top left corner of the field.
    fn origin(&mut self, fonts: &mut Fonts, theme: &Theme, size: Size) -> Point {
        let text = self.layout(fonts, theme).size();
        let space = size.width - 2.0 * PADDING - text.width;
        let left = if self.is_centered && space > 0.0 {
            space / 2.0
        } else {
            -self.scrolled
        };
        Point::new(PADDING + left, (size.height - text.height) / 2.0)
    }

    fn seen(&mut self, fonts: &mut Fonts, theme: &Theme) -> Caret {
        let position = self.caret;
        let caret = self.seen;
        caret.unwrap_or_else(|| self.layout(fonts, theme).caret(position))
    }

    /// Scrolls so that the caret stays in view.
    fn follow(&mut self, context: &mut Context<'_>) {
        let theme = context.theme();
        let room = (context.size().width - 2.0 * PADDING).max(0.0);
        let fonts = context.tree.fonts();
        let caret = self.seen(fonts, &theme);
        let text = self.layout(fonts, &theme);
        let (at, width) = (text.caret_area(caret, 1.0).x0, text.size().width);
        let hidden = (width - room).max(0.0);
        let scrolled = self.scrolled.clamp((at - room).max(0.0), at.max(0.0));
        self.scrolled = scrolled.min(hidden);
        context.repaint();
    }

    fn at(&mut self, point: Point, context: &mut Context<'_>) -> (Caret, Point) {
        let (theme, size) = (context.theme(), context.size());
        let fonts = context.tree.fonts();
        let origin = self.origin(fonts, &theme, size);
        let point = point - origin.to_vec2();
        (self.layout(fonts, &theme).caret_at(point), point)
    }

    fn move_to(&mut self, caret: Caret, keeps_anchor: bool, context: &mut Context<'_>) {
        let anchor = if keeps_anchor {
            self.anchor
        } else {
            caret.position()
        };
        self.select(anchor, caret.position(), context);
        self.seen = Some(caret);
        self.follow(context);
    }

    fn step(&mut self, step: Step, press: &KeyPress, context: &mut Context<'_>) {
        let theme = context.theme();
        let fonts = context.tree.fonts();
        let is_selecting = press.modifiers.contains(Modifiers::SHIFT);
        let seen = self.seen(fonts, &theme);
        let selection = self.selection();
        let text = self.layout(fonts, &theme);
        let mut caret = text.step(seen, step);
        if !is_selecting && !selection.is_empty() && matches!(step, Step::Left | Step::Right) {
            let ends = [text.caret(selection.start), text.caret(selection.end)];
            let left = |caret: &Caret| text.caret_area(*caret, 1.0).x0;
            let is_first_left = left(&ends[0]) <= left(&ends[1]);
            caret = ends[usize::from(is_first_left != (step == Step::Left))];
        }
        self.move_to(caret, is_selecting, context);
    }

    fn replace(&mut self, range: Range<usize>, with: &str, edit: Edit, context: &mut Context<'_>) {
        if range.is_empty() && with.is_empty() {
            return;
        }
        let joins = edit != Edit::Other && self.last_edit == Some(edit);
        if !joins || self.undo.is_empty() {
            if self.undo.len() == MOST_UNDO {
                self.undo.remove(0);
            }
            self.undo.push(self.state());
        }
        self.redo.clear();
        let caret = range.start + with.len();
        let mut text = self.text.clone();
        text.replace_range(range, with);
        self.show(
            State {
                text,
                anchor: caret,
                caret,
            },
            context,
        );
        self.last_edit = Some(edit);
        self.report(context);
    }

    fn report(&mut self, context: &mut Context<'_>) {
        if let Some(change) = &mut self.change {
            change(&self.text, context);
        }
    }

    fn travel(&mut self, is_undo: bool, context: &mut Context<'_>) {
        let now = self.state();
        let (from, to) = if is_undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        if let Some(state) = from.pop() {
            to.push(now);
            self.show(state, context);
            self.report(context);
        }
    }

    fn delete(&mut self, is_forward: bool, by_word: bool, context: &mut Context<'_>) {
        let mut range = self.selection();
        if range.is_empty() {
            let (before, after) = self.text.split_at(self.caret);
            let word = |text: &str, is_forward: bool| -> usize {
                let mut length = 0;
                let mut pieces: Vec<_> = text.split_word_bounds().collect();
                if !is_forward {
                    pieces.reverse();
                }
                for piece in pieces {
                    length += piece.len();
                    if !piece.trim().is_empty() {
                        break;
                    }
                }
                length
            };
            let length = match (is_forward, by_word) {
                (true, false) => after.graphemes(true).next().map_or(0, str::len),
                (false, false) => before.graphemes(true).next_back().map_or(0, str::len),
                (true, true) => word(after, true),
                (false, true) => word(before, false),
            };
            range = if is_forward {
                self.caret..self.caret + length
            } else {
                self.caret - length..self.caret
            };
        }
        self.replace(range, "", Edit::Deleting, context);
    }

    fn command(&mut self, press: &KeyPress, context: &mut Context<'_>) -> bool {
        let Key::Character(key) = &press.key else {
            return false;
        };
        let has_shift = press.modifiers.contains(Modifiers::SHIFT);
        match key.to_lowercase().as_str() {
            "a" => self.select_all(context),
            key @ ("c" | "x") => {
                let selection = self.selection();
                if !selection.is_empty() {
                    clipboard::copy(&self.text[selection.clone()]);
                    if key == "x" {
                        self.replace(selection, "", Edit::Other, context);
                    }
                }
            }
            "v" => {
                if let Some(text) = clipboard::paste() {
                    self.replace(self.selection(), &one_line(&text), Edit::Other, context);
                }
            }
            "z" => self.travel(!has_shift, context),
            "y" => self.travel(false, context),
            _ => return false,
        }
        true
    }

    fn key(&mut self, press: &KeyPress, context: &mut Context<'_>) -> bool {
        let apple = cfg!(target_vendor = "apple");
        let word = if apple {
            Modifiers::ALT
        } else {
            Modifiers::CONTROL
        };
        let by_word = press.modifiers.contains(word);
        let to_end = apple && press.has_command();
        let is_alt_graph = press
            .modifiers
            .contains(Modifiers::CONTROL | Modifiers::ALT);
        let Key::Named(key) = press.key else {
            if press.has_command() && !is_alt_graph {
                return self.command(press, context);
            }
            return true;
        };
        match key {
            NamedKey::ArrowLeft if to_end => self.step(Step::LineStart, press, context),
            NamedKey::ArrowRight if to_end => self.step(Step::LineEnd, press, context),
            NamedKey::ArrowLeft if by_word => self.step(Step::WordLeft, press, context),
            NamedKey::ArrowRight if by_word => self.step(Step::WordRight, press, context),
            NamedKey::ArrowLeft => self.step(Step::Left, press, context),
            NamedKey::ArrowRight => self.step(Step::Right, press, context),
            NamedKey::Home | NamedKey::ArrowUp => self.step(Step::LineStart, press, context),
            NamedKey::End | NamedKey::ArrowDown => self.step(Step::LineEnd, press, context),
            NamedKey::Backspace => self.delete(false, by_word, context),
            NamedKey::Delete => self.delete(true, by_word, context),
            NamedKey::Escape => self.finish(false, context),
            _ if is_enter(press) => self.finish(true, context),
            _ => return false,
        }
        true
    }

    fn finish(&mut self, is_kept: bool, context: &mut Context<'_>) {
        if let Some(finish) = &mut self.finish {
            finish(is_kept.then_some(&self.text), context);
        }
    }
}

/// Turns line breaks into spaces and drops other control characters.
fn one_line(text: &str) -> String {
    let text = text.trim_end_matches(['\r', '\n']).replace("\r\n", " ");
    let text = text.replace(['\r', '\n', '\t'], " ");
    text.chars().filter(|letter| !letter.is_control()).collect()
}

impl Component for TextField {
    fn layout(&mut self, context: &mut Context<'_>) {
        self.layout = None;
        self.seen = None;
        self.follow(context);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        theme.look.text_field(paint);
        let origin = self.origin(paint.fonts, theme, paint.size);
        let caret = self.seen(paint.fonts, theme);
        let selection = self.selection();
        let text = self.layout(paint.fonts, theme).clone();
        let inner = Rect::new(2.0, 1.0, paint.size.width - 2.0, paint.size.height - 1.0);
        paint.graphics.save();
        paint.graphics.clip_rect(inner);
        if paint.is_focused {
            for area in text.selection(selection) {
                let color = theme.colors.accent.multiply_alpha(0.35);
                paint
                    .graphics
                    .fill_rect(area + origin.to_vec2(), &color.into());
            }
        }
        if self.text.is_empty() && !self.hint.is_empty() {
            let area = Rect::new(origin.x, 0.0, inner.x1, paint.size.height);
            paint.text(&self.hint, &theme.text, area, theme.colors.weak_text);
        }
        let color = paint.tone(theme.colors.text);
        paint.graphics.text(&text, origin, &color.into());
        if paint.is_focused {
            let area = text.caret_area(caret, 1.5) + origin.to_vec2();
            paint.graphics.fill_rect(area, &color.into());
        }
        paint.graphics.restore();
    }

    fn measure(&self, _fonts: &mut Fonts, theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(160.0), line_height(theme))
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Down(pointer) if pointer.button == PointerButton::Left => {
                let (caret, point) = self.at(pointer.position, context);
                self.is_selecting = pointer.clicks == 1;
                match pointer.clicks {
                    1 => {
                        let keeps_anchor = pointer.modifiers.contains(Modifiers::SHIFT);
                        self.move_to(caret, keeps_anchor, context);
                    }
                    2 => {
                        let word = self.layout.as_ref().map(|text| text.word_at(point));
                        let word = word.unwrap_or_default();
                        self.select(word.start, word.end, context);
                    }
                    _ => self.select_all(context),
                }
                true
            }
            Event::Drag(pointer) => {
                if self.is_selecting {
                    let (caret, _) = self.at(pointer.position, context);
                    self.move_to(caret, true, context);
                }
                true
            }
            Event::Text(text) => {
                self.replace(self.selection(), &one_line(text), Edit::Typing, context);
                true
            }
            Event::KeyDown(press) => self.key(press, context),
            Event::KeyUp(_) | Event::Up(_) => true,
            Event::FocusLost => {
                self.finish(true, context);
                true
            }
            _ => false,
        }
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let mut shown = Description::new(Role::TextField, self.hint.as_str());
        shown.selection = Some((self.anchor, self.caret));
        Some(shown.value(self.text.as_str()))
    }

    fn act(
        &mut self,
        _part: Option<u32>,
        action: &AccessAction,
        context: &mut Context<'_>,
    ) -> bool {
        match action {
            AccessAction::SetText(text) => {
                self.set_text(text, context);
                self.report(context);
            }
            AccessAction::Select(range) => self.select(range.start, range.end, context),
            _ => return false,
        }
        true
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn cursor(&self, _point: Point) -> CursorIcon {
        CursorIcon::Text
    }
}
