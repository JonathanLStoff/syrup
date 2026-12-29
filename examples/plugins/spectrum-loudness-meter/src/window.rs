use syrup::audio_processors::EditorLink;
use syrup::dsp::analysis::MultiSpectrum;
use syrup::gui::graphics::geometry::{Rect, Size};
use syrup::gui::graphics::{Color, Fonts, TextAlign};
use syrup::gui::{
    Align, Button, Colors, Component, ComponentId, Context, Description, Event, Goniometer, Item,
    Paint, Panel, Role, ScrollView, SpectrumView, Theme, Track,
};
use syrup::processors::Params;

use crate::Controls;
use crate::engine::{HISTORY, Reading, Readings};

/// Below these widths, the parts of the window stand below each other.
const NARROW: f64 = 640.0;
const NARROW_TOOLS: f64 = 940.0;
const LOW: f32 = 20.0;
const HIGH: f32 = 20_000.0;
const POINTS: usize = 320;
/// How many samples the goniometer shows, counting both channels.
const TRAIL: usize = 2400;
const QUIETEST: f64 = -48.0;
const GREEN: Color = Color::from_rgb8(94, 200, 120);
const RED: Color = Color::from_rgb8(240, 90, 80);

pub(crate) const BACKGROUND: Color = Color::from_rgb8(16, 19, 26);

fn theme() -> Theme {
    let dark = Theme::dark().for_touch();
    Theme {
        colors: Colors {
            background: BACKGROUND,
            surface: Color::from_rgb8(25, 30, 40),
            control: Color::from_rgb8(48, 57, 75),
            accent: Color::from_rgb8(98, 168, 255),
            ..dark.colors
        },
        ..dark
    }
}

fn number(value: f64) -> String {
    if value.is_finite() {
        format!("{value:.1}")
    } else {
        "\u{2013}".to_owned()
    }
}

pub(crate) struct Window {
    link: EditorLink,
    readings: Readings,
    content: Option<ComponentId>,
}

impl Window {
    pub(crate) fn new(link: EditorLink, readings: Readings) -> Self {
        Self {
            link,
            readings,
            content: None,
        }
    }

    fn spectrum(&self) -> SpectrumView {
        let readings = self.readings.clone();
        let mut spectrum = MultiSpectrum::new(POINTS, LOW, HIGH).ok();
        let mut mono = Vec::with_capacity(HISTORY / 2);
        SpectrumView::new(LOW.into(), HIGH.into())
            .levels(-96.0, 0.0)
            .spectrum(move |levels| {
                let rate = readings.sample_rate();
                let Some(spectrum) = spectrum.as_mut().filter(|_| rate > 0.0) else {
                    return;
                };
                readings.samples(|samples| {
                    mono.clear();
                    let (pairs, _) = samples.as_chunks::<2>();
                    mono.extend(pairs.iter().map(|pair| (pair[0] + pair[1]) / 2.0));
                });
                spectrum.measure(&mono, rate, levels);
            })
    }

    fn stereo(&self) -> Panel {
        let readings = self.readings.clone();
        let scope = Goniometer::new(move |values| {
            readings.samples(|samples| {
                values.extend_from_slice(&samples[samples.len() - TRAIL..]);
            });
        });
        Panel::column()
            .gap(8.0)
            .with(scope, Item::new().grow(1.0).min_size(0.0, 0.0))
            .with(
                Correlation {
                    readings: self.readings.clone(),
                    shown: 0.0,
                },
                Item::new().rigid(),
            )
    }

    fn tools(&self) -> Panel {
        let readings = self.readings.clone();
        let reset = Button::new("Reset").on_click(move |_| readings.reset());
        let row = |gap| Panel::row().gap(gap).align(Align::Center);
        let wrapped = Panel::row().gaps(18.0, 6.0).align(Align::Center).wrap();
        let mut switches = row(18.0).narrow(NARROW_TOOLS, wrapped);
        for id in [
            "swap",
            "invert_left",
            "invert_right",
            "hold",
            "reset_on_start",
        ] {
            switches = switches.with(self.link.control(id), Item::new().rigid());
        }
        let choices = row(18.0)
            .with(self.link.control("gain"), Item::new().rigid())
            .with(self.link.control("listen"), Item::new().rigid())
            .with(self.link.control("target"), Item::new().rigid());
        row(18.0)
            .narrow(NARROW_TOOLS, Panel::column().gap(12.0))
            .with(choices, Item::new().rigid())
            .with(
                switches,
                Item::new().grow(1.0).narrow(NARROW_TOOLS, Item::new()),
            )
            .with(reset, Item::new().rigid())
    }
}

impl Component for Window {
    fn attached(&mut self, context: &mut Context<'_>) {
        let me = context.id();
        context.tree.set_theme(me, theme());
        let bars = Bars {
            readings: self.readings.clone(),
            controls: Controls::attach(self.link.params()),
            shown: Vec::new(),
        };
        let numbers = [
            ("Integrated", "LUFS", Reading::Integrated),
            ("Range", "LU", Reading::Range),
            ("True peak", "dBTP", Reading::TruePeak),
            ("Max momentary", "LUFS", Reading::LoudestMomentary),
            ("Max short-term", "LUFS", Reading::LoudestShortTerm),
        ];
        let columns = [Track::Share(1.0); 2];
        let mut row = Panel::row()
            .gap(12.0)
            .narrow(NARROW, Panel::grid(&columns).gap(8.0));
        for (name, unit, reading) in numbers {
            let number = Number {
                name,
                unit,
                reading,
                readings: self.readings.clone(),
                shown: String::new(),
            };
            let columns = if name == "Integrated" { 2 } else { 1 };
            let item = Item::new().grow(1.0);
            row = row.with(number, item.narrow(NARROW, Item::new().spans(columns, 1)));
        }
        let half = Item::new().height(165.0);
        let levels = Panel::row()
            .gap(12.0)
            .narrow(NARROW, Panel::grid(&columns).gap(8.0))
            .with(
                self.stereo(),
                Item::new()
                    .width(210.0)
                    .rigid()
                    .narrow(NARROW, half.clone()),
            )
            .with(bars, Item::new().width(150.0).rigid().narrow(NARROW, half));
        let top = Panel::row()
            .gap(12.0)
            .narrow(NARROW, Panel::column().gap(8.0))
            .with(
                self.spectrum(),
                Item::new()
                    .grow(1.0)
                    .min_size(0.0, 0.0)
                    .narrow(NARROW, Item::new().grow(1.0).min_size(0.0, 130.0)),
            )
            .with(levels, Item::new().rigid());
        let whole = Panel::column()
            .padding(16.0)
            .gap(12.0)
            .with(top, Item::new().grow(1.0).min_size(0.0, 130.0))
            .with(row, Item::new().rigid())
            .with(self.tools(), Item::new().rigid());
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

/// The three loudness meters with their highest values and the target.
struct Bars {
    readings: Readings,
    controls: Controls,
    shown: Vec<f64>,
}

impl Bars {
    fn values(&self) -> Vec<f64> {
        let readings = [
            Reading::Momentary,
            Reading::ShortTerm,
            Reading::Integrated,
            Reading::LoudestMomentary,
            Reading::LoudestShortTerm,
        ];
        let mut values: Vec<_> = readings.map(|reading| self.readings.get(reading)).into();
        values.push(self.controls.target.get().loudness());
        values
    }
}

impl Component for Bars {
    fn attached(&mut self, context: &mut Context<'_>) {
        self.shown = self.values();
        context.set_animated(true);
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(150.0), 160.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let [momentary, short, ..] = self.shown[..] else {
            return None;
        };
        let text = format!(
            "momentary {} LUFS, short-term {} LUFS",
            number(momentary),
            number(short)
        );
        Some(Description::new(Role::Meter, "Loudness").value(text))
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (area, theme) = (paint.bounds(), paint.theme);
        let colors = theme.colors;
        paint.fill_rounded(area, theme.radius, colors.surface);
        let mut style = theme.text.clone();
        style.size *= 0.75;
        let inner = Rect::new(38.0, 12.0, area.x1 - 10.0, area.y1 - 26.0);
        let part = |loudness: f64| (1.0 - loudness / QUIETEST).clamp(0.0, 1.0);
        let y = |loudness: f64| inner.y1 - part(loudness) * inner.height();
        style.align = TextAlign::End;
        for mark in [0.0, -12.0, -24.0, -36.0, -48.0] {
            let text = Rect::new(0.0, y(mark) - 7.0, 32.0, y(mark) + 7.0);
            paint.text(&format!("{mark:.0}"), &style, text, colors.weak_text);
        }
        style.align = TextAlign::Center;
        let [
            momentary,
            short,
            integrated,
            most_momentary,
            most_short,
            target,
        ] = self.shown[..]
        else {
            return;
        };
        let bars = [
            ("M", momentary, Some(most_momentary)),
            ("S", short, Some(most_short)),
            ("I", integrated, None),
        ];
        let width = inner.width() / 3.0;
        for (index, (name, value, most)) in bars.into_iter().enumerate() {
            let left = inner.x0 + width * index as f64;
            let bar = Rect::new(left + 3.0, inner.y0, left + width - 3.0, inner.y1);
            paint.graphics.fill_rect(bar, &colors.control.into());
            let color = if value > target + 1.0 {
                RED
            } else {
                colors.accent
            };
            let filled = Rect::new(bar.x0, y(value), bar.x1, bar.y1);
            paint.graphics.fill_rect(filled, &color.into());
            if let Some(most) = most.filter(|most| *most > QUIETEST) {
                let line = Rect::new(bar.x0, y(most) - 1.0, bar.x1, y(most) + 1.0);
                paint.graphics.fill_rect(line, &colors.text.into());
            }
            let text = Rect::new(bar.x0, inner.y1 + 4.0, bar.x1, area.y1 - 4.0);
            paint.text(name, &style, text, colors.weak_text);
        }
        let line = Rect::new(inner.x0, y(target) - 0.75, inner.x1, y(target) + 0.75);
        paint.graphics.fill_rect(line, &GREEN.into());
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) {
            let values = self.values();
            if values != self.shown {
                self.shown = values;
                context.repaint();
            }
        }
        false
    }
}

/// A large number with a name.
struct Number {
    name: &'static str,
    unit: &'static str,
    reading: Reading,
    readings: Readings,
    shown: String,
}

impl Component for Number {
    fn attached(&mut self, context: &mut Context<'_>) {
        self.shown = number(self.readings.get(self.reading));
        context.set_animated(true);
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(140.0), 56.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let text = format!("{} {}", self.shown, self.unit);
        Some(Description::new(Role::Meter, self.name).value(text))
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (area, theme) = (paint.bounds(), paint.theme);
        paint.fill_rounded(area, theme.radius, theme.colors.surface);
        let mut style = theme.text.clone();
        style.size *= 0.85;
        let name = Rect::new(10.0, 6.0, area.x1 - 6.0, 22.0);
        paint.text(self.name, &style, name, theme.colors.weak_text);
        let unit = Rect::new(area.x1 - 46.0, 30.0, area.x1 - 10.0, 48.0);
        style.align = TextAlign::End;
        paint.text(self.unit, &style, unit, theme.colors.weak_text);
        let mut style = theme.text.clone();
        style.size *= 1.6;
        style.has_even_digits = true;
        let value = Rect::new(10.0, 24.0, area.x1 - 50.0, 52.0);
        paint.text(&self.shown, &style, value, theme.colors.text);
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) {
            let text = number(self.readings.get(self.reading));
            if text != self.shown {
                self.shown = text;
                context.repaint();
            }
        }
        false
    }
}

/// Shows whether the channels agree, from -1 to 1.
struct Correlation {
    readings: Readings,
    shown: f64,
}

impl Component for Correlation {
    fn attached(&mut self, context: &mut Context<'_>) {
        context.set_animated(true);
    }

    fn measure(&self, _fonts: &mut Fonts, _theme: &Theme, width: Option<f64>) -> Size {
        Size::new(width.unwrap_or(200.0), 30.0)
    }

    fn describe(&self, _size: Size, _theme: &Theme) -> Option<Description> {
        let text = format!("{:.2}", self.shown);
        Some(Description::new(Role::Meter, "Correlation").value(text))
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (area, colors) = (paint.bounds(), paint.theme.colors);
        let bar = Rect::new(0.0, 0.0, area.x1, 10.0);
        paint.fill_rounded(bar, 3.0, colors.control);
        let middle = area.center().x;
        let end = middle + self.shown.clamp(-1.0, 1.0) * middle;
        let color = if self.shown < 0.0 { RED } else { colors.accent };
        let filled = Rect::new(middle.min(end), 0.0, middle.max(end), 10.0);
        paint.graphics.fill_rect(filled, &color.into());
        let mut style = paint.theme.text.clone();
        style.size *= 0.75;
        let below = Rect::new(0.0, 12.0, area.x1, area.y1);
        for (text, align) in [
            ("-1", TextAlign::Start),
            ("0", TextAlign::Center),
            ("+1", TextAlign::End),
        ] {
            style.align = align;
            paint.text(text, &style, below, colors.weak_text);
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if matches!(event, Event::Frame(_)) {
            let value = self.readings.get(Reading::Correlation);
            if (value - self.shown).abs() > 0.002 {
                self.shown = value;
                context.repaint();
            }
        }
        false
    }
}
