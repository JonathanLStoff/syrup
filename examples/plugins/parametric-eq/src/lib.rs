//! An equalizer with 8 bands.
//!
//! The curve in the window comes from the coefficients of the filters, so it shows what you hear.

mod controls;
mod engine;

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::rc::Rc;
use std::sync::Arc;

use syrup::audio_basics::ChannelSet;
use syrup::dsp::analysis::Spectrum;
use syrup::dsp::math::gain_to_decibels;
use syrup::gui_extra::WebEditor;
use syrup::processors::{
    AaxCategory, AaxIds, AaxLayoutIds, AuIds, BusLayout, Editor, ParamSpec, ParamStore, Params,
    Plugin, PluginDescriptor, PresetManager,
};

use controls::BANDS;
pub use controls::{Controls, Kind, Placement, Slope};
pub use engine::EqProcessor;
use engine::{Link, SPECTRUM_SIZE, Settings};

mod ui {
    include!(concat!(env!("OUT_DIR"), "/ui.rs"));
}

mod presets {
    include!(concat!(env!("OUT_DIR"), "/presets.rs"));
}

const ID: &str = "com.syrup.example.parametric_eq";
const NAME: &str = "SYRUP Parametric EQ";
const VENDOR: &str = "SYRUP";
const LOW: f64 = 20.0;
const HIGH: f64 = 20_000.0;
const POINTS: usize = 200;
/// Music falls by about this much in each octave, so the display adds it back.
const TILT: f32 = 3.0;

pub struct ParametricEq {
    link: Arc<Link>,
    params: ParamStore,
}

fn frequency(point: usize) -> f64 {
    LOW * (HIGH / LOW).powf(point as f64 / (POINTS - 1) as f64)
}

/// Works out the curve of the middle, the curve of the side, and then the curve of each band.
fn curves(controls: Controls, link: Arc<Link>) -> impl FnMut(&mut Vec<f32>) {
    let mut known = None;
    let mut curves = vec![0.0; POINTS * (BANDS + 2)];
    move |values| {
        let sample_rate = f64::from(link.sample_rate());
        let now = (controls.bands().map(Settings::read), sample_rate);
        if known != Some(now) {
            known = Some(now);
            curves.fill(0.0);
            let (sums, bands) = curves.split_at_mut(POINTS * 2);
            let (middle, side) = sums.split_at_mut(POINTS);
            for (settings, curve) in now.0.iter().zip(bands.chunks_exact_mut(POINTS)) {
                let sections = settings.sections(sample_rate);
                for (point, level) in curve.iter_mut().enumerate() {
                    let frequency = frequency(point).min(sample_rate * 0.499);
                    let gain = sections.iter().fold(1.0, |gain, section| {
                        gain * section.magnitude(sample_rate, frequency)
                    });
                    *level = gain_to_decibels(gain).max(-120.0) as f32;
                    if settings.on && settings.placement != Placement::Side {
                        middle[point] += *level;
                    }
                    if settings.on && settings.placement != Placement::Mid {
                        side[point] += *level;
                    }
                }
            }
        }
        values.extend_from_slice(&curves);
    }
}

fn spectrum(link: Arc<Link>, tap: usize) -> impl FnMut(&mut Vec<f32>) {
    let mut spectrum = Spectrum::new(SPECTRUM_SIZE, POINTS, LOW as f32, HIGH as f32).ok();
    move |levels| {
        link.beat();
        let Some(spectrum) = &mut spectrum else {
            return;
        };
        link.samples(tap, |samples| {
            spectrum.measure(samples, link.sample_rate(), levels);
        });
        for (point, level) in levels.iter_mut().enumerate() {
            *level += TILT * (frequency(point) / 1000.0).log2() as f32;
        }
    }
}

impl Plugin for ParametricEq {
    type Processor = EqProcessor;

    const AU: Option<AuIds> = Some(AuIds::new(b"Syrp", b"SyEQ"));
    const AAX: Option<AaxIds> = Some(
        AaxIds::new(b"Syrp", b"SyEQ", b"SyQ1")
            .other_layouts(&[AaxLayoutIds::new(b"SyQ2")])
            .category(AaxCategory::Equalizer),
    );

    fn descriptor() -> PluginDescriptor {
        PluginDescriptor {
            description: env!("CARGO_PKG_DESCRIPTION").to_owned(),
            other_layouts: vec![BusLayout::effect(ChannelSet::Mono)],
            control_interval: NonZeroUsize::new(32),
            ..PluginDescriptor::effect(ID, NAME, VENDOR)
        }
        .version(env!("CARGO_PKG_VERSION"))
    }

    fn params() -> Vec<ParamSpec> {
        Controls::declared()
    }

    fn new(params: &ParamStore) -> Self {
        Self {
            link: Arc::default(),
            params: params.clone(),
        }
    }

    fn processor(&mut self, params: &ParamStore) -> Self::Processor {
        EqProcessor::new(Controls::attach(params), Arc::clone(&self.link))
    }

    fn editor(&mut self) -> Option<Box<dyn Editor>> {
        let solo = Arc::clone(&self.link);
        let editor = WebEditor::new(VENDOR, NAME, ui::FILES)
            .size(900, 520)
            .resizable((720, 440), (1600, 1000))
            .phone((300, 240))
            .telemetry(
                "curves",
                curves(Controls::attach(&self.params), Arc::clone(&self.link)),
            )
            .telemetry("before", spectrum(Arc::clone(&self.link), 0))
            .telemetry("after", spectrum(Arc::clone(&self.link), 1))
            .on_message(move |name, data, _| {
                if name == "solo" {
                    let band = data.as_u64().unwrap_or(0);
                    solo.set_solo(u32::try_from(band).unwrap_or(0));
                }
            });
        let editor = match self.presets() {
            Some(presets) => editor.presets(Rc::new(RefCell::new(presets))),
            None => editor,
        };
        Some(Box::new(editor))
    }

    fn presets(&self) -> Option<PresetManager> {
        let presets = PresetManager::new(VENDOR, NAME, ID).ok()?;
        Some(presets.factory(presets::FILES))
    }
}

syrup::export_plugin!(ParametricEq);
