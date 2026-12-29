use std::collections::VecDeque;
use std::time::Duration;

use syrup::audio_processors::{EditorLink, PresetBar};
use syrup::dsp::analysis::PeakReader;
use syrup::gui::graphics::geometry::{BezPath, Rect, Size};
use syrup::gui::graphics::{Color, Fill, Fonts};
use syrup::gui::{
    Align, Colors, Component, ComponentId, Context, Description, Event, Item, Label, Meter, Paint,
    Panel, Role, ScrollView, Theme, Track,
};

use crate::{Readers, all_presets};

const TRACE_SECONDS: f64 = 5.0;
/// Below this width, the parts of the window stand below each other.
const NARROW: f64 = 640.0;
/// Below this width, there is no room for everything in one row.
const MEDIUM: f64 = 780.0;
const TRACE_RANGE: f64 = 24.0;

pub(crate) const BACKGROUND: Color = Color::from_rgb8(17, 22, 28);

fn theme() -> Theme {
    let dark = Theme::dark().for_touch();
    Theme {
        colors: Colors {
            background: BACKGROUND,
            surface: Color::from_rgb8(25, 32, 41),
            control: Color::from_rgb8(45, 56, 69),
            accent: Color::from_rgb8(64, 196, 170),
            ..dark.colors
        },
        ..dark
    }
}

pub(crate) struct Window {
    link: EditorLink,
    readers: Readers,
    content: Option<ComponentId>,
}

impl Window {
    pub(crate) fn new(link: EditorLink, readers: Readers) -> Self {
        Self {
            link,
            readers,
            content: None,
        }
    }

    fn meters(name: &str, mut reader: PeakReader) -> Panel {
        let meter = Meter::new(move |levels| reader.read(levels)).named(format!("{name} level"));
        Panel::column()
            .gap(6.0)
            .align(Align::Center)
            .with(meter, Item::new().grow(1.0).width(26.0))
            .with(Label::new(name).weak(), Item::new())
    }

    fn knobs(&self, title: &str, switch: &str, ids: &[&str]) -> Panel {
        let columns = [Track::Share(1.0); 3];
        let mut row = Panel::row()
            .gap(10.0)
            .align(Align::End)
            .narrow(MEDIUM, Panel::grid(&columns).gap(8.0));
        for id in ids {
            row = row.with(self.link.control(id), Item::new().grow(1.0));
        }
        let title = Panel::row()
            .gap(14.0)
            .align(Align::Center)
            .with(Label::new(title).weight(600.0), Item::new().rigid())
            .with(self.link.control(switch), Item::new().rigid());
        Panel::column()
            .gap(12.0)
            .with(title, Item::new())
            .with(row, Item::new())
    }
}

impl Component for Window {
    fn attached(&mut self, context: &mut Context<'_>) {
        let me = context.id();
        context.tree.set_theme(me, theme());
        let reduction = self.readers.reduction.clone();
        let mut whole = Panel::column().padding(16.0).gap(14.0);
        if let Some(presets) = all_presets() {
            let bar = PresetBar::new(&self.link, presets);
            whole = whole.with(bar, Item::new().rigid());
        }
        let levels = Panel::row()
            .gap(14.0)
            .with(
                Self::meters("In", self.readers.input.clone()),
                Item::new().rigid(),
            )
            .with(Trace::new(reduction), Item::new().grow(1.0))
            .with(
                Self::meters("Out", self.readers.output.clone()),
                Item::new().rigid(),
            );
        let gate = [
            "threshold",
            "hysteresis",
            "range",
            "attack",
            "hold",
            "gate_release",
        ];
        let controls = Panel::row()
            .gap(28.0)
            .narrow(NARROW, Panel::column().gap(16.0))
            .with(
                self.knobs("Noise gate", "gate", &gate),
                Item::new().grow(6.0).narrow(MEDIUM, Item::new().grow(1.0)),
            )
            .with(
                self.knobs("Limiter", "live", &["drive", "ceiling", "release"]),
                Item::new().grow(3.0).narrow(MEDIUM, Item::new().grow(1.0)),
            );
        let whole = whole
            .with(levels, Item::new().grow(1.0).min_size(0.0, 90.0))
            .with(controls, Item::new().rigid());
        self.content = Some(context.add(ScrollView::vertical(whole)).id());
    }

    fn content(&self) -> Option<ComponentId> {
        self.content
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let area = paint.bounds();
        let color = paint.theme.colors.background;
        paint.graphics.fill_rect(area, &color.into());
    }
}

/// Shows how much the limiter and the gate turned down over the last seconds.
struct Trace {
    reader: PeakReader,
    values: Vec<f32>,
    /// The age in seconds and the reduction of the limiter and the gate in dB.
    points: VecDeque<(f64, [f64; 2])>,
}

impl Trace {
    fn new(reader: PeakReader) -> Self {
        Self {
            reader,
            values: Vec::new(),
            points: VecDeque::new(),
        }
    }

    fn update(&mut self, elapsed: Duration) {
        let elapsed = elapsed.as_secs_f64();
        for (age, _) in &mut self.points {
            *age += elapsed;
        }
        // One point beyond the edge keeps the line complete there.
        while self.points.len() > 1 && self.points[1].0 > TRACE_SECONDS {
            self.points.pop_front();
        }
        self.values.clear();
        self.reader.read(&mut self.values);
        let value = |index| {
            self.values
                .get(index)
                .map_or(0.0, |value| f64::from(*value).max(0.0))
        };
        self.points.push_back((0.0, [value(0), value(1)]));
    }
}

impl Component for Trace {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(300.0), 100.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let [limiter, gate] = self.points.back().map_or([0.0; 2], |point| point.1);
        let shown = Description::new(Role::Meter, "Gain reduction");
        Some(shown.value(format!("limiter -{limiter:.0} dB, gate -{gate:.0} dB")))
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (area, theme) = (paint.bounds(), paint.theme);
        let colors = theme.colors;
        paint.fill_rounded(area, theme.radius, colors.surface);
        let mut style = theme.text.clone();
        style.size *= 0.75;
        let y = |reduction: f64| (reduction / TRACE_RANGE).min(1.0) * (area.height() - 4.0) + 2.0;
        for level in [6.0, 12.0, 18.0] {
            let line = Rect::new(0.0, y(level), area.width(), y(level) + 1.0);
            let color = colors.control.multiply_alpha(0.5);
            paint.graphics.fill_rect(line, &color.into());
            let text = Rect::new(6.0, y(level), 60.0, y(level) + 14.0);
            paint.text(&format!("-{level:.0} dB"), &style, text, colors.weak_text);
        }
        let x = |age: f64| area.width() * (1.0 - age / TRACE_SECONDS);
        for (index, color) in [(1, colors.weak_text), (0, colors.accent)] {
            let mut path = BezPath::new();
            for (place, (age, reduction)) in self.points.iter().enumerate() {
                let point = (x(*age), y(reduction[index]));
                if place == 0 {
                    path.move_to(point);
                } else {
                    path.line_to(point);
                }
            }
            if self.points.len() < 2 {
                continue;
            }
            paint.stroke(&path, 1.5, color);
            path.line_to((area.width(), 0.0));
            path.line_to((x(self.points[0].0), 0.0));
            path.close_path();
            let color = color.multiply_alpha(0.2);
            paint.graphics.fill(&path, Fill::NonZero, &color.into());
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if let Event::Frame(elapsed) = event {
            self.update(*elapsed);
            context.repaint();
        }
        false
    }
}
