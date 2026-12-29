use std::cell::RefCell;
use std::rc::Rc;

use syrup::audio_processors::{EditorLink, PresetBar};
use syrup::gui::graphics::Color;
use syrup::gui::{
    Align, Colors, Component, ComponentId, Context, Item, Paint, Panel, SpectrumView, Theme,
};
use syrup::processors::{Params, PresetManager};

use crate::engine::{Places, settings};
use crate::{Controls, ID, NAME, VENDOR, presets};

const LOW: f64 = 20.0;
const HIGH: f64 = 20_000.0;
const RANGE: f64 = 24.0;
/// How much of the way to the latest value the display moves in each picture.
const GLIDE: f64 = 0.35;

fn theme() -> Theme {
    let dark = Theme::dark();
    Theme {
        colors: Colors {
            background: Color::from_rgb8(24, 18, 32),
            surface: Color::from_rgb8(35, 27, 46),
            control: Color::from_rgb8(66, 52, 84),
            accent: Color::from_rgb8(196, 140, 255),
            ..dark.colors
        },
        ..dark
    }
}

pub(crate) struct Window {
    link: EditorLink,
    places: Places,
    content: Option<ComponentId>,
}

impl Window {
    pub(crate) fn new(link: EditorLink, places: Places) -> Self {
        Self {
            link,
            places,
            content: None,
        }
    }

    /// The response of one channel now.
    fn response(&self, channel: usize) -> impl FnMut(f64) -> f64 + 'static {
        let controls = Controls::attach(self.link.params());
        let places = self.places.clone();
        let shown = Rc::new(RefCell::new(None::<f64>));
        move |frequency| {
            let [left, right, sample_rate] = places.read();
            let place = if channel == 0 { left } else { right };
            let settings = settings(&controls);
            let (target, sample_rate) = if sample_rate > 0.0 {
                (place.log2(), sample_rate)
            } else {
                (settings.centre.log2(), 48_000.0)
            };
            let mut shown = shown.borrow_mut();
            if frequency <= LOW {
                let last = shown.unwrap_or(target);
                let next = last + (target - last) * GLIDE;
                let is_there = (target - next).abs() < 0.001;
                *shown = Some(if is_there { target } else { next });
            }
            let place = shown.unwrap_or(target).exp2();
            settings.gain_at(frequency, place, sample_rate)
        }
    }

    fn controls(&self, ids: &[&str]) -> Panel {
        let mut row = Panel::row().gap(14.0).align(Align::Center);
        for id in ids {
            row = row.with(self.link.control(id), Item::new().grow(1.0));
        }
        row
    }
}

impl Component for Window {
    fn attached(&mut self, context: &mut Context<'_>) {
        let me = context.id();
        context.tree.set_theme(me, theme());
        let view = SpectrumView::new(LOW, HIGH)
            .response(RANGE, self.response(0))
            .response(RANGE, self.response(1));
        let mut whole = Panel::column().padding(16.0).gap(14.0);
        if let Ok(manager) = PresetManager::new(VENDOR, NAME, ID) {
            let bar = PresetBar::new(&self.link, manager.factory(presets::FILES));
            whole = whole.with(bar, Item::new().rigid());
        }
        let ids = [
            "stages", "shape", "rate", "centre", "range", "stereo", "feedback", "mix",
        ];
        let whole = whole
            .with(view, Item::new().grow(1.0).min_size(0.0, 80.0))
            .with(self.controls(&ids), Item::new().rigid());
        self.content = Some(context.add(whole).id());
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
