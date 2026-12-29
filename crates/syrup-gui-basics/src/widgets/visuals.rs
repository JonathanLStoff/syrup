use std::time::Duration;

use syrup_graphics::geometry::{BezPath, Line, Point, Rect, Shape, Size};
use syrup_graphics::{Color, Fill, Fonts};

use crate::{
    AccessAction, AccessNumber, Component, Context, Description, Event, Paint, Role, Theme,
};

/// Appends the latest numbers to a list. The web page of a plugin uses the same closures.
pub(super) type Read = Box<dyn FnMut(&mut Vec<f32>)>;

/// How far screen readers move the playhead at once, of the whole sound.
const SEEK_STEP: f64 = 0.01;
const FALL_PER_SECOND: f32 = 24.0;
const HOLD: Duration = Duration::from_millis(1500);
const OVER: Color = Color::from_rgb8(239, 68, 68);

fn part(value: f32, range: (f32, f32)) -> f64 {
    f64::from(((value - range.0) / (range.1 - range.0)).clamp(0.0, 1.0))
}

pub(super) fn refill(read: &mut Read, values: &mut Vec<f32>) -> bool {
    let old = std::mem::take(values);
    values.reserve(old.len());
    read(values);
    old != *values
}

#[derive(Clone, Copy, Debug)]
struct Level {
    shown: f32,
    peak: f32,
    age: Duration,
}

/// Shows a level in decibels for each channel. It is horizontal when it is wider than high.
pub struct Meter {
    read: Read,
    values: Vec<f32>,
    levels: Vec<Level>,
    range: (f32, f32),
    is_reduction: bool,
    name: String,
}

impl std::fmt::Debug for Meter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Meter")
            .field("levels", &self.levels)
            .finish_non_exhaustive()
    }
}

impl Meter {
    /// Shows levels from -60 to 6 dB, and holds each peak for a moment.
    pub fn new(read: impl FnMut(&mut Vec<f32>) + 'static) -> Self {
        Self {
            read: Box::new(read),
            values: Vec::new(),
            levels: Vec::new(),
            range: (-60.0, 6.0),
            is_reduction: false,
            name: "Level".to_owned(),
        }
    }

    /// Shows gain reduction from 0 down to -24 dB, and fills from the top.
    pub fn reduction(read: impl FnMut(&mut Vec<f32>) + 'static) -> Self {
        Self {
            range: (-24.0, 0.0),
            is_reduction: true,
            ..Self::new(read)
        }
    }

    pub fn range(mut self, low: f32, high: f32) -> Self {
        self.range = if high > low { (low, high) } else { self.range };
        self
    }

    /// What screen readers call it.
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    fn update(&mut self, elapsed: Duration) -> bool {
        refill(&mut self.read, &mut self.values);
        let rest = if self.is_reduction {
            self.range.1
        } else {
            self.range.0
        };
        let new = Level {
            shown: rest,
            peak: rest,
            age: Duration::ZERO,
        };
        let has_new_count = self.levels.len() != self.values.len();
        self.levels.resize(self.values.len(), new);
        let fall = elapsed.as_secs_f32() * FALL_PER_SECOND;
        let mut has_moved = has_new_count;
        for (level, value) in self.levels.iter_mut().zip(&self.values) {
            let value = if value.is_nan() { rest } else { *value };
            let old = *level;
            if self.is_reduction {
                level.shown = value.min(level.shown + fall).min(rest);
            } else {
                level.shown = value.max(level.shown - fall).max(rest);
                level.age = level.age.saturating_add(elapsed);
                if value >= level.peak || level.age > HOLD {
                    level.peak = level.shown;
                    level.age = Duration::ZERO;
                }
            }
            has_moved |= old.shown != level.shown || old.peak != level.peak;
        }
        has_moved
    }
}

impl Component for Meter {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        const GAP: f64 = 2.0;
        let colors = paint.theme.colors;
        let size = paint.size;
        let is_wide = size.width > size.height;
        let (length, across) = if is_wide {
            (size.width, size.height)
        } else {
            (size.height, size.width)
        };
        let count = self.levels.len().max(1) as f64;
        let thickness = ((across - GAP * (count - 1.0)) / count).max(1.0);
        let range = self.range;
        let mut bar = |from: f64, to: f64, channel: usize, color: Color| {
            let start = channel as f64 * (thickness + GAP);
            let (from, to) = (from * length, to * length);
            let area = if is_wide {
                Rect::new(from, start, to, start + thickness)
            } else {
                Rect::new(start, length - to, start + thickness, length - from)
            };
            let color = paint.tone(color);
            paint.graphics.fill_rect(area, &color.into());
        };
        for channel in 0..self.levels.len().max(1) {
            bar(0.0, 1.0, channel, colors.control);
        }
        for (channel, level) in self.levels.iter().enumerate() {
            if self.is_reduction {
                bar(part(level.shown, range), 1.0, channel, colors.accent);
                continue;
            }
            let (shown, full) = (part(level.shown, range), part(0.0, range));
            bar(0.0, shown.min(full), channel, colors.accent);
            if level.shown > 0.0 {
                bar(full, shown, channel, OVER);
            }
            let peak = part(level.peak, range);
            if peak > 0.0 {
                let color = if level.peak > 0.0 { OVER } else { colors.text };
                bar((peak - 1.5 / length).max(0.0), peak, channel, color);
            }
        }
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, _width: Option<f64>) -> Size {
        Size::new(16.0, 120.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let (low, high) = self.range;
        let shown = self.levels.iter().map(|level| level.shown);
        let level = if self.is_reduction {
            shown.fold(high, f32::min)
        } else {
            shown.fold(low, f32::max)
        };
        Some(Description::new(Role::Meter, self.name.as_str()).value(format!("{level:.0} dB")))
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if let Event::Frame(elapsed) = event
            && self.update(*elapsed)
        {
            context.repaint();
        }
        false
    }
}

/// Draws samples from -1 to 1. It starts where the signal rises through zero, so that a steady
/// tone stands still.
pub struct Scope {
    read: Read,
    values: Vec<f32>,
}

impl std::fmt::Debug for Scope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Scope")
            .field("samples", &self.values.len())
            .finish_non_exhaustive()
    }
}

impl Scope {
    /// Shows half of the samples that `read` gives, because the start moves.
    pub fn new(read: impl FnMut(&mut Vec<f32>) + 'static) -> Self {
        Self {
            read: Box::new(read),
            values: Vec::new(),
        }
    }
}

impl Component for Scope {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let colors = paint.theme.colors;
        let bounds = paint.bounds();
        paint.fill_rounded(bounds, paint.theme.radius, colors.surface);
        let middle = bounds.center().y;
        let zero = Line::new((0.0, middle), (bounds.x1, middle)).to_path(0.1);
        paint.stroke(&zero, 1.0, colors.control);
        let length = self.values.len() / 2;
        if length == 0 {
            return;
        }
        let rises = |index: &usize| self.values[index - 1] < 0.0 && self.values[*index] >= 0.0;
        let start = (1..length).find(rises).unwrap_or(0);
        let shown = &self.values[start..start + length];
        let line = columns(shown, bounds.width() as usize);
        let path = outline(&line, bounds);
        paint.stroke(&path, 1.5, colors.accent);
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(200.0), 80.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Image, "Oscilloscope"))
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) && refill(&mut self.read, &mut self.values) {
            context.repaint();
        }
        false
    }
}

/// Draws the left channel against the right one. Mono is a line straight up, and channels that
/// cancel each other lie flat.
pub struct Goniometer {
    read: Read,
    values: Vec<f32>,
}

impl std::fmt::Debug for Goniometer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Goniometer")
            .field("samples", &self.values.len())
            .finish_non_exhaustive()
    }
}

impl Goniometer {
    /// `read` gives samples in turns, left and then right.
    pub fn new(read: impl FnMut(&mut Vec<f32>) + 'static) -> Self {
        Self {
            read: Box::new(read),
            values: Vec::new(),
        }
    }
}

impl Component for Goniometer {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (colors, bounds) = (paint.theme.colors, paint.bounds());
        paint.fill_rounded(bounds, paint.theme.radius, colors.surface);
        let center = bounds.center();
        let radius = bounds.width().min(bounds.height()) / 2.0 - 6.0;
        let place = |left: f64, right: f64| {
            let half = radius / 2.0;
            Point::new(
                center.x + (right - left) * half,
                center.y - (left + right) * half,
            )
        };
        for (left, right) in [(1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, -1.0)] {
            let line = Line::new(place(-left, -right), place(left, right)).to_path(0.1);
            paint.stroke(&line, 1.0, colors.control.multiply_alpha(0.6));
        }
        let sample = |sample: f32| {
            let sample = if sample.is_finite() { sample } else { 0.0 };
            f64::from(sample.clamp(-1.0, 1.0))
        };
        let mut path = BezPath::new();
        for (index, pair) in self.values.as_chunks::<2>().0.iter().enumerate() {
            let at = place(sample(pair[0]), sample(pair[1]));
            if index == 0 {
                path.move_to(at);
            } else {
                path.line_to(at);
            }
        }
        if self.values.len() > 3 {
            paint.stroke(&path, 1.0, colors.accent.multiply_alpha(0.7));
        }
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        let width = width.unwrap_or(180.0);
        Size::new(width, width)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Image, "Stereo image"))
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) && refill(&mut self.read, &mut self.values) {
            context.repaint();
        }
        false
    }
}

/// The lowest and the highest sample of each column.
fn columns(samples: &[f32], count: usize) -> Vec<(f32, f32)> {
    let column = |index: usize| {
        let from = index * samples.len() / count;
        let to = ((index + 1) * samples.len() / count).clamp(from + 1, samples.len());
        let samples = samples[from..to].iter();
        samples.fold((f32::MAX, f32::MIN), |(low, high), sample| {
            (low.min(*sample), high.max(*sample))
        })
    };
    (0..count).map(column).collect()
}

fn outline(columns: &[(f32, f32)], area: Rect) -> BezPath {
    let y = |sample: f32| {
        let sample = f64::from(if sample.is_finite() { sample } else { 0.0 });
        area.center().y - sample.clamp(-1.0, 1.0) * area.height() * 0.48
    };
    let mut path = BezPath::new();
    for (index, (low, high)) in columns.iter().enumerate() {
        let x = area.x0 + index as f64 + 0.5;
        let ends = [y(*high), y(*low)];
        if index == 0 {
            path.move_to((x, ends[0]));
        } else {
            path.line_to((x, ends[0]));
        }
        if low != high {
            path.line_to((x, ends[1]));
        }
    }
    path
}

type Response = Box<dyn FnMut(f64) -> f64>;

/// Draws levels over pitch, the response of a filter over it, or both.
pub struct SpectrumView {
    read: Option<Read>,
    values: Vec<f32>,
    shown: Vec<f32>,
    levels: (f32, f32),
    pitches: (f64, f64),
    responses: Vec<Response>,
    response_range: f64,
    /// The last drawn responses, to notice changes.
    curves: Vec<Vec<f64>>,
}

impl std::fmt::Debug for SpectrumView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpectrumView")
            .field("points", &self.values.len())
            .field("pitches", &self.pitches)
            .finish_non_exhaustive()
    }
}

impl SpectrumView {
    const CURVE_POINTS: usize = 256;

    /// Shows pitches from `low` to `high` hertz.
    pub fn new(low: f64, high: f64) -> Self {
        let is_valid = low > 0.0 && high > low;
        Self {
            read: None,
            values: Vec::new(),
            shown: Vec::new(),
            levels: (-90.0, 6.0),
            pitches: if is_valid {
                (low, high)
            } else {
                (20.0, 20_000.0)
            },
            responses: Vec::new(),
            response_range: 24.0,
            curves: Vec::new(),
        }
    }

    /// Adds levels in decibels, spread evenly over the pitches from left to right.
    pub fn spectrum(mut self, read: impl FnMut(&mut Vec<f32>) + 'static) -> Self {
        self.read = Some(Box::new(read));
        self
    }

    /// Adds a curve that tells the gain in decibels at a frequency in hertz. The view shows it from
    /// `-range` to `range`. More calls add more curves, which are paler.
    pub fn response(mut self, range: f64, response: impl FnMut(f64) -> f64 + 'static) -> Self {
        self.responses.push(Box::new(response));
        self.response_range = range.abs().max(1.0);
        self
    }

    pub fn levels(mut self, low: f32, high: f32) -> Self {
        self.levels = if high > low { (low, high) } else { self.levels };
        self
    }

    /// The frequency at a part of the width, from 0 to 1.
    pub fn frequency_at(&self, position: f64) -> f64 {
        let (low, high) = self.pitches;
        low * (high / low).powf(position)
    }

    /// The part of the width where a frequency is.
    pub fn position_of(&self, frequency: f64) -> f64 {
        let (low, high) = self.pitches;
        (frequency / low).ln() / (high / low).ln()
    }

    fn update(&mut self) -> bool {
        let mut has_moved = false;
        if let Some(read) = &mut self.read {
            self.values.clear();
            read(&mut self.values);
            if self.shown.len() != self.values.len() {
                self.shown.clone_from(&self.values);
                has_moved = true;
            }
            for (shown, level) in self.shown.iter_mut().zip(&self.values) {
                let level = level.max(self.levels.0);
                let next = if level > *shown {
                    level
                } else {
                    *shown + (level - *shown) * 0.15
                };
                has_moved |= (next - *shown).abs() > 0.05;
                *shown = next;
            }
        }
        if !self.responses.is_empty() {
            let last = (Self::CURVE_POINTS - 1) as f64;
            let points = (0..Self::CURVE_POINTS).map(|index| index as f64 / last);
            let pitches: Vec<_> = points.map(|point| self.frequency_at(point)).collect();
            let curves = self.responses.iter_mut();
            let curves = curves.map(|response| pitches.iter().copied().map(response).collect());
            let curves: Vec<Vec<f64>> = curves.collect();
            has_moved |= curves != self.curves;
            self.curves = curves;
        }
        has_moved
    }
}

impl Component for SpectrumView {
    fn attached(&mut self, context: &mut Context<'_>) {
        self.update();
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let (colors, bounds) = (theme.colors, paint.bounds());
        paint.fill_rounded(bounds, theme.radius, colors.surface);
        let mut style = theme.text.clone();
        style.size *= 0.75;
        for (frequency, name) in [(100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")] {
            let place = self.position_of(frequency);
            if place > 0.0 && place < 1.0 {
                let x = (place * bounds.width()).round() + 0.5;
                let line = Line::new((x, 0.0), (x, bounds.height())).to_path(0.1);
                paint.stroke(&line, 1.0, colors.control.multiply_alpha(0.6));
                let text = paint.fonts.text(name, &style, None);
                let at = Point::new(x + 3.0, bounds.height() - text.size().height - 2.0);
                let color = paint.tone(colors.weak_text);
                paint.graphics.text(&text, at, &color.into());
            }
        }
        if self.shown.len() > 1 {
            let last = (self.shown.len() - 1) as f64;
            let mut path = BezPath::new();
            for (index, level) in self.shown.iter().enumerate() {
                let x = index as f64 / last * bounds.width();
                let y = bounds.height() * (1.0 - part(*level, self.levels));
                if index == 0 {
                    path.move_to((x, y));
                } else {
                    path.line_to((x, y));
                }
            }
            let is_behind = !self.responses.is_empty();
            let color = if is_behind {
                colors.weak_text
            } else {
                colors.accent
            };
            paint.stroke(&path, 1.0, color);
            path.line_to((bounds.x1, bounds.y1));
            path.line_to((bounds.x0, bounds.y1));
            path.close_path();
            let color = paint.tone(color.multiply_alpha(0.25));
            paint.graphics.fill(&path, Fill::NonZero, &color.into());
        }
        for (place, curve) in self.curves.iter().enumerate().rev() {
            let last = (curve.len() - 1) as f64;
            let mut path = BezPath::new();
            for (index, gain) in curve.iter().enumerate() {
                let part = (gain / self.response_range).clamp(-1.1, 1.1);
                let y = bounds.center().y - part * bounds.height() / 2.0;
                let x = index as f64 / last * bounds.width();
                if index == 0 {
                    path.move_to((x, y));
                } else {
                    path.line_to((x, y));
                }
            }
            let opacity = if place == 0 { 1.0 } else { 0.4 };
            paint.stroke(&path, 2.0, colors.accent.multiply_alpha(opacity));
        }
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(300.0), 140.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        Some(Description::new(Role::Image, "Spectrum"))
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) && self.update() {
            context.repaint();
        }
        false
    }
}

/// Appends the lowest and the highest sample of a number of columns, for a channel and a part of
/// the sound from 0 to 1. Returns `false` while the sound still loads.
type Overview = Box<dyn FnMut(usize, (f64, f64), usize, &mut Vec<(f32, f32)>) -> bool>;

type Seek = dyn FnMut(f64, &mut Context<'_>);

/// Draws the waveform of a whole sound, or a part of it.
pub struct WaveformView {
    overview: Overview,
    channels: usize,
    part: (f64, f64),
    is_loaded: bool,
    playhead: Option<f64>,
    seek: Option<Box<Seek>>,
}

impl std::fmt::Debug for WaveformView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WaveformView")
            .field("part", &self.part)
            .field("is_loaded", &self.is_loaded)
            .finish_non_exhaustive()
    }
}

impl WaveformView {
    pub fn new(
        channels: usize,
        overview: impl FnMut(usize, (f64, f64), usize, &mut Vec<(f32, f32)>) -> bool + 'static,
    ) -> Self {
        Self {
            overview: Box::new(overview),
            channels: channels.max(1),
            part: (0.0, 1.0),
            is_loaded: false,
            playhead: None,
            seek: None,
        }
    }

    /// Runs with a place from 0 to 1 when the user clicks or drags.
    pub fn on_seek(mut self, seek: impl FnMut(f64, &mut Context<'_>) + 'static) -> Self {
        self.seek = Some(Box::new(seek));
        self
    }

    /// Shows a part of the sound, from 0 to 1.
    pub fn show_part(&mut self, start: f64, end: f64, context: &mut Context<'_>) {
        if end > start {
            self.part = (start.max(0.0), end.min(1.0));
            context.repaint();
        }
    }

    /// Shows where the sound plays, from 0 to 1.
    pub fn set_playhead(&mut self, place: Option<f64>, context: &mut Context<'_>) {
        if self.playhead != place {
            let old = std::mem::replace(&mut self.playhead, place);
            for place in [old, place].into_iter().flatten() {
                let x = self.x_of(place, context.size().width);
                let area = Rect::new(x - 2.0, 0.0, x + 2.0, context.size().height);
                context.tree.repaint_area(context.id(), area);
            }
        }
    }

    fn x_of(&self, place: f64, width: f64) -> f64 {
        (place - self.part.0) / (self.part.1 - self.part.0) * width
    }
}

impl Component for WaveformView {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let theme = paint.theme;
        let (colors, bounds) = (theme.colors, paint.bounds());
        paint.fill_rounded(bounds, theme.radius, colors.surface);
        let height = bounds.height() / self.channels as f64;
        let mut is_loaded = true;
        for channel in 0..self.channels {
            let top = channel as f64 * height;
            let area = Rect::new(0.0, top, bounds.width(), top + height);
            let mut columns = Vec::new();
            let count = bounds.width() as usize;
            is_loaded &= (self.overview)(channel, self.part, count, &mut columns);
            for (low, high) in &mut columns {
                let least = (1.0 / height) as f32;
                *low = low.min(-least);
                *high = high.max(least);
            }
            let mut path = BezPath::new();
            let y =
                |sample: f32| area.center().y - f64::from(sample.clamp(-1.0, 1.0)) * height * 0.48;
            let tops = columns.iter().enumerate().map(|(x, (_, high))| (x, *high));
            let bottoms = columns.iter().enumerate().map(|(x, (low, _))| (x, *low));
            for (index, (x, sample)) in tops.chain(bottoms.rev()).enumerate() {
                let point = (x as f64 + 0.5, y(sample));
                if index == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
            if !columns.is_empty() {
                path.close_path();
                let color = paint.tone(colors.accent);
                paint.graphics.fill(&path, Fill::NonZero, &color.into());
            }
        }
        self.is_loaded = is_loaded;
        if let Some(place) = self.playhead {
            let x = self.x_of(place, bounds.width());
            let area = Rect::new(x - 0.75, 0.0, x + 0.75, bounds.height());
            paint.graphics.fill_rect(area, &colors.text.into());
        }
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(300.0), 48.0 * self.channels as f64)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let Some(playhead) = self.playhead.filter(|_| self.seek.is_some()) else {
            return Some(Description::new(Role::Image, "Waveform"));
        };
        let number = AccessNumber {
            value: playhead,
            min: self.part.0,
            max: self.part.1,
            step: Some(SEEK_STEP),
        };
        let shown = Description::new(Role::Slider, "Waveform").number(number);
        Some(shown.value(format!("{:.0} %", playhead * 100.0)))
    }

    fn act(
        &mut self,
        _part: Option<u32>,
        action: &AccessAction,
        context: &mut Context<'_>,
    ) -> bool {
        let playhead = self.playhead.unwrap_or(self.part.0);
        let place = match action {
            AccessAction::Increase => playhead + SEEK_STEP,
            AccessAction::Decrease => playhead - SEEK_STEP,
            AccessAction::SetNumber(place) => *place,
            _ => return false,
        };
        if let Some(seek) = &mut self.seek {
            seek(place.clamp(self.part.0, self.part.1), context);
        }
        self.seek.is_some()
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        match event {
            Event::Frame(_) => {
                if !self.is_loaded {
                    context.repaint();
                }
                true
            }
            Event::Down(pointer) | Event::Drag(pointer) => {
                let Some(seek) = &mut self.seek else {
                    return false;
                };
                let part = pointer.position.x / context.size().width.max(1.0);
                let place = self.part.0 + part.clamp(0.0, 1.0) * (self.part.1 - self.part.0);
                seek(place, context);
                true
            }
            _ => false,
        }
    }
}
