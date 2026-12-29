use std::sync::{Arc, Mutex, PoisonError};

use syrup_audio_basics::midi::EventBuffer;
use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut};
use syrup_audio_devices::{AudioCallback, MidiReceiver, MidiSender, StreamInfo};
use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, ParamStore, PluginDescriptor, ProcessSetup, Transport,
};

use crate::ports::PortChannels;
use crate::render::{Incoming, Ports, Renderer};

const EVENTS: usize = 4096;
const TEMPO: f64 = 120.0;

/// Runs any processor on an audio device, with notes from and to MIDI ports. Give it to an
/// [`AudioDeviceManager`](syrup_audio_devices::AudioDeviceManager).
///
/// It plays the main input and output. A mono device gets both sides of a stereo output.
pub struct ProcessorPlayer<A> {
    renderer: Renderer<A>,
    params: ParamStore,
    name: String,
    layout: BusLayout,
    receiver: MidiReceiver,
    sender: MidiSender,
    events: EventBuffer,
    audio: AudioBuffer<f32>,
    pointers: Vec<Pointer>,
    sample_rate: f64,
    problem: PlayerProblem,
    is_ready: bool,
}

/// Says why a [`ProcessorPlayer`] is silent.
#[derive(Clone, Debug, Default)]
pub struct PlayerProblem(Arc<Mutex<Option<String>>>);

impl PlayerProblem {
    /// The error of the processor's last [`AudioProcessor::prepare`].
    pub fn get(&self) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl<A> std::fmt::Debug for ProcessorPlayer<A> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProcessorPlayer")
            .field("name", &self.name)
            .field("is_ready", &self.is_ready)
            .finish_non_exhaustive()
    }
}

#[repr(transparent)]
struct Pointer(*mut f32);

// SAFETY: each pointer is written and used during one call of `process` only.
unsafe impl Send for Pointer {}

impl<A: AudioProcessor> ProcessorPlayer<A> {
    pub fn new(
        processor: A,
        descriptor: &PluginDescriptor,
        params: &ParamStore,
        (receiver, sender): (MidiReceiver, MidiSender),
    ) -> Self {
        Self {
            renderer: Renderer::new(processor, descriptor, params),
            params: params.clone(),
            name: descriptor.name.clone(),
            layout: descriptor.layout,
            receiver,
            sender,
            events: EventBuffer::with_capacity(EVENTS),
            audio: AudioBuffer::default(),
            pointers: Vec::new(),
            sample_rate: 0.0,
            problem: PlayerProblem::default(),
            is_ready: false,
        }
    }

    pub fn problem(&self) -> PlayerProblem {
        self.problem.clone()
    }

    fn read_input(&mut self, input: &dyn Channels<f32>) {
        let wanted = self.layout.input.channels();
        for index in 0..self.audio.channel_count() {
            let target = self.audio.channel_mut(index);
            let source = match input.channel_count() {
                _ if index >= wanted => None,
                1 => Some(0),
                count => (index < count).then_some(index),
            };
            match source {
                Some(source) => target.copy_from_slice(input.channel(source)),
                None => target.fill(0.0),
            }
        }
    }

    fn write_output(&self, output: &mut dyn ChannelsMut<f32>) {
        let count = self.layout.output.channels();
        let is_mono_device = output.channel_count() == 1;
        for index in 0..output.channel_count() {
            let target = output.channel_mut(index);
            match count {
                0 => {}
                1 if index < 2 => target.copy_from_slice(self.audio.channel(0)),
                2.. if is_mono_device => {
                    let pair = self.audio.channel(0).iter().zip(self.audio.channel(1));
                    for (target, (left, right)) in target.iter_mut().zip(pair) {
                        *target = (left + right) * 0.5;
                    }
                }
                _ if index < count => target.copy_from_slice(self.audio.channel(index)),
                _ => {}
            }
        }
    }
}

impl<A: AudioProcessor> AudioCallback for ProcessorPlayer<A> {
    fn prepare(&mut self, info: &StreamInfo) {
        self.sample_rate = info.sample_rate;
        let channels = self
            .layout
            .input
            .channels()
            .max(self.layout.output.channels());
        self.audio = AudioBuffer::new(channels, info.max_frames);
        self.pointers = Vec::with_capacity(channels);
        let setup = ProcessSetup {
            sample_rate: info.sample_rate,
            max_frames: info.max_frames,
            layout: self.layout,
        };
        self.renderer.workgroup.clone_from(&info.workgroup);
        let result = self.renderer.prepare(&setup, false);
        self.is_ready = result.is_ok();
        *self
            .problem
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = result.err().map(|error| error.to_string());
    }

    fn process(&mut self, input: &dyn Channels<f32>, output: &mut dyn ChannelsMut<f32>) {
        let frames = output.frames();
        if !self.is_ready || self.audio.set_frames(frames).is_err() {
            return;
        }
        while self.params.next_edit().is_some() {}
        self.read_input(input);
        self.events.clear();
        self.receiver
            .collect(&mut self.events, frames, self.sample_rate);
        self.pointers.clear();
        for index in 0..self.audio.channel_count() {
            let pointer = self.audio.channel_mut(index).as_mut_ptr();
            self.pointers.push(Pointer(pointer));
        }
        let pointers = self.pointers.as_ptr().cast::<*mut f32>();
        // SAFETY: `Pointer` has the layout of its field, and each points at `frames` samples of a
        // channel that nothing else uses until the ports are gone.
        let ports = unsafe { PortChannels::new(pointers, self.pointers.len(), frames) };
        let Some(ports) = ports else {
            return;
        };
        let (sender, sample_rate) = (&self.sender, self.sample_rate);
        let events = self.events.events().iter();
        self.renderer.render(
            &self.name,
            &self.params,
            frames,
            Ports {
                output: ports,
                sidechain: None,
            },
            Transport {
                playing: Some(false),
                tempo: Some(TEMPO),
                time_signature: Some((4, 4)),
                ..Transport::default()
            },
            None,
            events.map(|event| (event.frame, Incoming::Midi(event.packet))),
            |outgoing| sender.send(outgoing.midi, outgoing.start, sample_rate),
        );
        self.write_output(output);
    }
}
