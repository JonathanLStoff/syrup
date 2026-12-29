use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[cfg(any(feature = "format-vst3", feature = "format-clap"))]
use syrup_audio_basics::ChannelsMut;
use syrup_audio_basics::midi::{EventBuffer, MidiMessage, NoteModulation, SysexCollector, Ump};
use syrup_audio_basics::{AudioBuffer, Channels, Sample, ScopedNoDenormals};
use syrup_audio_processors_headless::{
    AudioProcessor, BusLayout, ParamStore, PluginDescriptor, PluginError, ProcessBlock,
    ProcessSetup, Transport, Workers,
};
use syrup_rt::{Workgroup, count_rt_allocs, permit_rt_allocs};

#[cfg(any(feature = "format-vst3", feature = "format-clap"))]
use crate::notes::{Expression, NoteAddress};
use crate::notes::{HostNote, HostNotes};
use crate::ports::PortChannels;

const MIDI_CAPACITY: usize = 4096;
const SYSEX_CAPACITY: usize = 1 << 16;
const ALL_NOTES_OFF: u8 = 123;

/// Runs plugin code so that a panic cannot unwind into the host.
pub(crate) fn contain<R>(fallback: R, run: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or(fallback)
}

/// Something the host sends at a point in time.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Incoming<'a> {
    Param {
        index: usize,
        value: f64,
    },
    /// The normalized value moves in a straight line and reaches `to` at the frame `end`.
    /// `is_continued` says that it starts at the last frame of the block before.
    #[cfg(any(syrup_au, feature = "format-vst3"))]
    Ramp {
        index: usize,
        to: f64,
        end: u32,
        is_continued: bool,
    },
    Midi(Ump),
    #[cfg(any(feature = "format-vst3", feature = "format-clap"))]
    NoteOn {
        id: Option<i32>,
        channel: u8,
        key: u8,
        velocity: u16,
    },
    #[cfg(any(feature = "format-vst3", feature = "format-clap"))]
    Expression {
        address: NoteAddress,
        expression: Expression,
    },
    /// Moves a parameter for all notes without a change of its value.
    #[cfg(feature = "format-clap")]
    Offset {
        index: usize,
        amount: f64,
    },
    #[cfg(feature = "format-clap")]
    NoteOffset {
        address: NoteAddress,
        index: usize,
        amount: f64,
    },
    /// A whole system exclusive message.
    Sysex(&'a [u8]),
    AllNotesOff {
        channel: Option<u8>,
    },
    Transport(Transport),
}

/// What the processor sent while it ran one part of a block.
pub(crate) struct Outgoing<'a> {
    pub(crate) midi: &'a EventBuffer,
    /// The notes that no longer sound, and when they ended.
    #[cfg_attr(not(feature = "format-clap"), allow(dead_code))]
    pub(crate) ended: &'a [(u32, HostNote)],
    /// Holds long messages until the next host block.
    pub(crate) sysex: &'a mut SysexCollector,
    /// The frame that all others count from.
    pub(crate) start: u32,
}

/// The audio of one host block. `output` already holds the input.
pub(crate) struct Ports<S = f32> {
    pub(crate) output: PortChannels<S>,
    pub(crate) sidechain: Option<PortChannels<S>>,
}

/// A parameter on its way from one normalized value to another.
struct Ramp {
    index: usize,
    /// The time of `from`, which may be one frame before the block.
    start: f64,
    end: usize,
    from: f64,
    to: f64,
}

/// Runs a processor for any plugin format, splitting blocks where values change.
pub(crate) struct Renderer<A> {
    processor: A,
    params: ParamStore,
    midi_in: EventBuffer,
    midi_later: EventBuffer,
    midi_out: EventBuffer,
    sysex_out: SysexCollector,
    notes: HostNotes,
    modulations: Vec<NoteModulation>,
    ended_notes: EventBuffer,
    ended: Vec<(u32, HostNote)>,
    ramps: Vec<Ramp>,
    control_interval: Option<NonZeroUsize>,
    converted: Converted,
    sample_rate: f64,
    reduction: f64,
    failed: bool,
    warned: bool,
    /// What [`ProcessBlock::workgroup`] offers.
    pub(crate) workgroup: Option<Workgroup>,
}

impl<A: AudioProcessor> Renderer<A> {
    pub(crate) fn new(processor: A, descriptor: &PluginDescriptor, params: &ParamStore) -> Self {
        Self {
            processor,
            params: params.clone(),
            midi_in: EventBuffer::with_capacity(MIDI_CAPACITY),
            midi_later: EventBuffer::with_capacity(MIDI_CAPACITY),
            midi_out: EventBuffer::with_capacity(MIDI_CAPACITY),
            sysex_out: SysexCollector::with_capacity(SYSEX_CAPACITY),
            notes: HostNotes::new(),
            modulations: Vec::with_capacity(MIDI_CAPACITY),
            ended_notes: EventBuffer::with_capacity(MIDI_CAPACITY),
            ended: Vec::with_capacity(MIDI_CAPACITY),
            ramps: Vec::with_capacity(params.len()),
            control_interval: descriptor.control_interval,
            converted: Converted::default(),
            sample_rate: 0.0,
            reduction: 0.0,
            failed: false,
            warned: false,
            workgroup: None,
        }
    }

    /// `is_double` says that blocks of `f64` may come.
    pub(crate) fn prepare(
        &mut self,
        setup: &ProcessSetup,
        is_double: bool,
    ) -> Result<(), PluginError> {
        self.params.set_prepared(true);
        self.processor.prepare(setup)?;
        if is_double {
            let BusLayout {
                input,
                output,
                sidechain,
            } = setup.layout;
            let channels = input.channels().max(output.channels());
            self.converted = Converted {
                audio: AudioBuffer::new(channels, setup.max_frames),
                sidechain: AudioBuffer::new(sidechain.channels(), setup.max_frames),
            };
        }
        self.notes.clear();
        self.sample_rate = setup.sample_rate;
        self.failed = false;
        Ok(())
    }

    #[cfg(syrup_aax)]
    pub(crate) fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// The largest gain reduction in the last host block, in dB from 0 up.
    #[cfg(syrup_aax)]
    pub(crate) fn gain_reduction(&self) -> f64 {
        self.reduction
    }

    pub(crate) fn processor(&self) -> &A {
        &self.processor
    }

    /// Keeps the plugin silent until it is prepared again.
    #[cfg(feature = "format-lv2")]
    pub(crate) fn fail(&mut self) {
        self.failed = true;
    }

    #[cfg(any(
        syrup_au,
        feature = "format-vst3",
        feature = "format-clap",
        feature = "format-lv2"
    ))]
    pub(crate) fn release(&mut self) {
        self.params.set_prepared(false);
        contain((), || self.processor.release());
    }

    pub(crate) fn reset(&mut self) {
        self.notes.clear();
        if !contain(false, || {
            self.processor.reset();
            true
        }) {
            self.failed = true;
        }
    }

    /// Processes one host block. `incoming` must be in time order, and `send` receives what the
    /// processor sends.
    ///
    /// A processor that panics is silenced until it is prepared again.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render<'b, S: HostSample>(
        &mut self,
        name: &str,
        params: &ParamStore,
        frames: usize,
        mut ports: Ports<S>,
        transport: Transport,
        workers: Option<&dyn Workers>,
        incoming: impl Iterator<Item = (u32, Incoming<'b>)>,
        mut send: impl FnMut(Outgoing<'_>),
    ) {
        let _denormals = ScopedNoDenormals::new();
        self.reduction = 0.0;
        let (finished, heap_use) = count_rt_allocs(|| {
            contain(false, || {
                self.split(
                    &mut Host {
                        params,
                        frames,
                        ports: &mut ports,
                        start: 0,
                        transport,
                        transport_start: 0,
                        workers,
                        send: &mut send,
                    },
                    incoming,
                );
                true
            })
        });
        if !finished {
            self.failed = true;
        }
        if self.failed {
            self.reduction = 0.0;
            ports.output.load(None);
        }
        if heap_use > 0 && !self.warned {
            self.warned = true;
            permit_rt_allocs(|| {
                eprintln!("SYRUP: \"{name}\" used the heap {heap_use} times in one audio block");
            });
        }
    }

    fn split<'b, S: HostSample>(
        &mut self,
        host: &mut Host<'_, S>,
        incoming: impl Iterator<Item = (u32, Incoming<'b>)>,
    ) {
        self.midi_in.clear();
        self.sysex_out.clear();
        self.modulations.clear();
        self.ramps.clear();
        let last = host.frames.saturating_sub(1);
        while let Some(packet) = host.params.next_note() {
            if let Some(MidiMessage::NoteOff { channel, note, .. }) = packet.to_midi1() {
                self.notes.release(channel, note);
            }
            self.midi_in.push(0, packet);
        }
        for (time, incoming) in incoming {
            let time = (time as usize).clamp(host.start, last.max(host.start));
            let offset = (time - host.start) as u32;
            match incoming {
                Incoming::Midi(packet) => {
                    if let Some(MidiMessage::NoteOff { channel, note, .. }) = packet.to_midi1() {
                        self.notes.release(channel, note);
                    }
                    self.midi_in.push(offset, packet);
                }
                #[cfg(any(feature = "format-vst3", feature = "format-clap"))]
                Incoming::NoteOn {
                    id,
                    channel,
                    key,
                    velocity,
                } => {
                    self.notes.release(channel, key);
                    self.notes.start(id, channel, key);
                    let packet = Ump::note_on(0, channel, key, velocity);
                    self.midi_in.push(offset, packet);
                }
                #[cfg(any(feature = "format-vst3", feature = "format-clap"))]
                Incoming::Expression {
                    address,
                    expression,
                } => {
                    let midi = &mut self.midi_in;
                    self.notes.express(address, expression, |packet| {
                        midi.push(offset, packet);
                    });
                }
                #[cfg(feature = "format-clap")]
                Incoming::Offset { index, amount } => {
                    self.advance(host, time);
                    host.params.set_offset(index, amount);
                }
                #[cfg(feature = "format-clap")]
                Incoming::NoteOffset {
                    address,
                    index,
                    amount,
                } => {
                    let address = self.notes.locate(address);
                    if let Some(address) =
                        address.filter(|_| self.modulations.len() < self.modulations.capacity())
                    {
                        self.modulations.push(NoteModulation {
                            frame: offset,
                            parameter: index,
                            channel: address.channel,
                            note: address.key,
                            amount,
                        });
                    }
                }
                Incoming::Sysex(bytes) => {
                    for packet in Ump::sysex(0, bytes) {
                        self.midi_in.push(offset, packet);
                    }
                }
                Incoming::AllNotesOff { channel } => {
                    for channel in channel.map_or(0..16, |channel| channel..channel + 1) {
                        let packet = Ump::control_change(0, channel, ALL_NOTES_OFF, 0);
                        self.midi_in.push(offset, packet);
                    }
                }
                Incoming::Param { index, value } => {
                    let ramp = self.ramps.iter().position(|ramp| ramp.index == index);
                    if ramp.is_some_and(|ramp| self.ramps[ramp].end == time && time == last) {
                        continue;
                    }
                    self.advance(host, time);
                    if let Some(ramp) = ramp {
                        self.ramps.swap_remove(ramp);
                    }
                    host.params.set(index, value);
                }
                #[cfg(any(syrup_au, feature = "format-vst3"))]
                Incoming::Ramp {
                    index,
                    to,
                    end,
                    is_continued,
                } => {
                    self.advance(host, time);
                    self.ramps.retain(|ramp| ramp.index != index);
                    let from = host.params.get(index);
                    let ramp = Ramp {
                        index,
                        start: if is_continued { -1.0 } else { time as f64 },
                        end: (end as usize).max(time + 1),
                        from: host.params.spec(index).to_normalized(from),
                        to,
                    };
                    if self.ramps.len() < self.ramps.capacity() {
                        self.ramps.push(ramp);
                    }
                }
                Incoming::Transport(update) => {
                    self.advance(host, time);
                    host.transport = update;
                    host.transport_start = time;
                }
            }
        }
        self.advance(host, host.frames);
        for ramp in self.ramps.drain(..) {
            let value = host.params.spec(ramp.index).from_normalized(ramp.to);
            host.params.set(ramp.index, value);
        }
    }

    /// Processes everything before the frame `end`.
    fn advance<S: HostSample>(&mut self, host: &mut Host<'_, S>, end: usize) {
        while host.start < end {
            let start = host.start;
            let stop = match self.control_interval {
                Some(most) if !self.ramps.is_empty() => end.min((start / most + 1) * most.get()),
                _ => end,
            };
            for ramp in &self.ramps {
                let slope = (ramp.to - ramp.from) / (ramp.end as f64 - ramp.start);
                let now = ramp.from + slope * (start as f64 - ramp.start);
                host.params.set_moving(ramp.index, now, slope);
            }
            let offset = (stop - start) as u32;
            self.midi_in.split_off_into(offset, &mut self.midi_later);
            let due = self
                .modulations
                .partition_point(|modulation| modulation.frame < offset);
            self.run(host, stop, due);
            std::mem::swap(&mut self.midi_in, &mut self.midi_later);
            self.modulations.drain(..due);
            for modulation in &mut self.modulations {
                modulation.frame -= offset;
            }
            host.start = stop;
        }
    }

    /// Processes up to the frame `end`, with the first `due` modulations.
    fn run<S: HostSample>(&mut self, host: &mut Host<'_, S>, end: usize, due: usize) {
        if self.failed {
            return;
        }
        let start = host.start;
        let mut audio = host.ports.output.range(start, end);
        let sidechain = host.ports.sidechain.as_mut();
        let sidechain = sidechain.map(|port| port.range(start, end));
        self.midi_out.clear();
        self.ended_notes.clear();
        self.ended.clear();
        let passed = start - host.transport_start;
        let mut block = ProcessBlock {
            audio: &mut audio,
            sidechain: sidechain.as_ref().map(|port| port as &dyn Channels<S>),
            midi_in: &self.midi_in,
            midi_out: &mut self.midi_out,
            modulations: &self.modulations[..due],
            ended_notes: &mut self.ended_notes,
            workers: host.workers,
            workgroup: self.workgroup.as_ref(),
            transport: host.transport.advanced(passed, self.sample_rate),
        };
        S::process(&mut self.processor, &mut block, &mut self.converted);
        self.reduction = self.reduction.max(self.processor.gain_reduction());
        for event in self.ended_notes.events() {
            if let Some(MidiMessage::NoteOff { channel, note, .. }) = event.midi1() {
                let ended = self.notes.end(channel, note);
                self.ended.extend(ended.map(|note| (event.frame, note)));
            }
        }
        (host.send)(Outgoing {
            midi: &self.midi_out,
            ended: &self.ended,
            sysex: &mut self.sysex_out,
            start: start as u32,
        });
    }
}

/// One host block and how far it is processed.
struct Host<'a, S> {
    params: &'a ParamStore,
    frames: usize,
    ports: &'a mut Ports<S>,
    start: usize,
    transport: Transport,
    transport_start: usize,
    workers: Option<&'a dyn Workers>,
    send: &'a mut dyn FnMut(Outgoing<'_>),
}

/// Single-precision copies of the audio of a double-precision host.
#[derive(Default)]
pub(crate) struct Converted {
    audio: AudioBuffer<f32>,
    sidechain: AudioBuffer<f32>,
}

/// The number formats that hosts use for audio.
pub(crate) trait HostSample: Sample {
    fn process<A: AudioProcessor>(
        processor: &mut A,
        block: &mut ProcessBlock<'_, Self>,
        converted: &mut Converted,
    );
}

impl HostSample for f32 {
    fn process<A: AudioProcessor>(
        processor: &mut A,
        block: &mut ProcessBlock<'_>,
        _converted: &mut Converted,
    ) {
        processor.process(block);
    }
}

#[cfg(any(feature = "format-vst3", feature = "format-clap"))]
impl HostSample for f64 {
    fn process<A: AudioProcessor>(
        processor: &mut A,
        block: &mut ProcessBlock<'_, Self>,
        converted: &mut Converted,
    ) {
        if let Some(processor) = processor.double() {
            processor.process_double(block);
            return;
        }
        let frames = block.audio.frames();
        let Converted { audio, sidechain } = converted;
        if audio.set_frames(frames).is_err() || sidechain.set_frames(frames).is_err() {
            block.audio.clear();
            return;
        }
        convert(&*block.audio, audio);
        if let Some(source) = block.sidechain {
            convert(source, sidechain);
        }
        processor.process(&mut ProcessBlock {
            audio,
            sidechain: block.sidechain.map(|_| &*sidechain as &dyn Channels<f32>),
            midi_in: block.midi_in,
            midi_out: block.midi_out,
            modulations: block.modulations,
            ended_notes: block.ended_notes,
            workers: block.workers,
            workgroup: block.workgroup,
            transport: block.transport,
        });
        convert(audio, block.audio);
    }
}

#[cfg(any(feature = "format-vst3", feature = "format-clap"))]
fn convert<A: Sample, B: Sample>(
    source: &(impl Channels<A> + ?Sized),
    target: &mut (impl ChannelsMut<B> + ?Sized),
) {
    for index in 0..target.channel_count().min(source.channel_count()) {
        let samples = source.channel(index).iter();
        for (to, from) in target.channel_mut(index).iter_mut().zip(samples) {
            *to = B::from_f64(from.to_f64());
        }
    }
}
