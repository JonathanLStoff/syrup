use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use syrup::dsp::{Phaser, PhaserSettings, ProcessSpec, Processor, SmoothedValue, Sweep};
use syrup::processors::{AudioProcessor, PluginError, ProcessBlock, ProcessSetup};

use crate::{Controls, Shape};

const SMOOTHING: f64 = 0.03;
/// How long the effect fades out and in around a change of the stages.
const FADE: f64 = 0.01;

/// Where the filters of the first two channels are, and the sample rate, all in hertz.
#[derive(Clone, Default)]
pub(crate) struct Places(Arc<[AtomicU32; 3]>);

impl Places {
    fn write(&self, values: [f64; 3]) {
        for (slot, value) in self.0.iter().zip(values) {
            slot.store((value as f32).to_bits(), Ordering::Relaxed);
        }
    }

    pub(crate) fn read(&self) -> [f64; 3] {
        [0, 1, 2].map(|slot| f64::from(f32::from_bits(self.0[slot].load(Ordering::Relaxed))))
    }
}

pub(crate) fn settings(controls: &Controls) -> PhaserSettings {
    PhaserSettings {
        stages: controls.stages.get().count(),
        rate: controls.rate.get(),
        depth: controls.range.get(),
        centre: controls.centre.get(),
        feedback: controls.feedback.get() / 100.0,
        mix: controls.mix.get() / 100.0,
        spread: controls.stereo.get() / 360.0,
        sweep: match controls.shape.get() {
            Shape::Sine => Sweep::Sine,
            Shape::Triangle => Sweep::Triangle,
            Shape::SampleAndHold => Sweep::SampleAndHold,
        },
    }
}

pub struct PhaserProcessor {
    controls: Controls,
    places: Places,
    sample_rate: f64,
    phaser: Phaser,
    stages: usize,
    /// The center in octaves, the range, the feedback, the mix and the stereo offset.
    smooth: [SmoothedValue; 5],
    fade: SmoothedValue,
}

impl PhaserProcessor {
    pub(crate) fn new(controls: Controls, places: Places) -> Self {
        Self {
            stages: controls.stages.get().count(),
            controls,
            places,
            sample_rate: 48_000.0,
            phaser: Phaser::default(),
            smooth: std::array::from_fn(|_| SmoothedValue::new(0.0)),
            fade: SmoothedValue::new(1.0),
        }
    }

    fn set_targets(&mut self, wanted: &PhaserSettings) {
        let is_bypassed = self.controls.bypass.get();
        let targets = [
            wanted.centre.log2(),
            wanted.depth,
            wanted.feedback,
            if is_bypassed { 0.0 } else { wanted.mix },
            wanted.spread,
        ];
        for (value, target) in self.smooth.iter_mut().zip(targets) {
            value.set_target(target);
        }
    }

    fn next_settings(&mut self, wanted: &PhaserSettings) -> PhaserSettings {
        if wanted.stages != self.stages {
            self.fade.set_target(0.0);
        }
        let fade = self.fade.tick();
        if fade <= 0.0 {
            self.stages = wanted.stages;
            self.fade.set_target(1.0);
        }
        let [centre, depth, feedback, mix, spread] =
            self.smooth.each_mut().map(SmoothedValue::tick);
        PhaserSettings {
            stages: self.stages,
            depth,
            centre: centre.exp2(),
            feedback,
            mix: mix * fade,
            spread,
            ..*wanted
        }
    }
}

impl AudioProcessor for PhaserProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        self.sample_rate = setup.sample_rate;
        let channels = setup.layout.output.channels();
        let spec = ProcessSpec::new(setup.sample_rate, setup.max_frames, channels)?;
        Processor::<f32>::prepare(&mut self.phaser, spec)?;
        for value in &mut self.smooth {
            value.prepare(setup.sample_rate, SMOOTHING);
        }
        self.fade.prepare(setup.sample_rate, FADE);
        self.reset();
        Ok(())
    }

    fn reset(&mut self) {
        let wanted = settings(&self.controls);
        self.stages = wanted.stages;
        self.set_targets(&wanted);
        self.smooth.iter_mut().for_each(SmoothedValue::finish);
        self.fade.jump_to(1.0);
        self.phaser.set(wanted);
        Processor::<f32>::reset(&mut self.phaser);
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        let wanted = settings(&self.controls);
        self.set_targets(&wanted);
        for frame in 0..block.audio.frames() {
            let settings = self.next_settings(&wanted);
            self.phaser.set(settings);
            self.phaser.tick(&mut *block.audio, frame);
        }
        let last = block.audio.channel_count().saturating_sub(1).min(1);
        let places = [0, last].map(|channel| self.phaser.frequency(channel));
        self.places.write([places[0], places[1], self.sample_rate]);
    }
}
