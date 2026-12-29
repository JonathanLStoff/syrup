use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use syrup_audio_basics::midi::{EventBuffer, MidiEvent};
use syrup_audio_basics::{AudioBuffer, Channels, ChannelsMut, vector};
use syrup_rt::{Consumer, Producer, spsc};

use crate::{AudioProcessor, BusLayout, PluginError, ProcessBlock, ProcessSetup, Tail};

const PLANS: usize = 8;
const EVENTS: usize = 2048;

type BoxedProcessor = Box<dyn AudioProcessor>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GraphError {
    #[error("this node is not in the graph")]
    MissingNode,
    #[error("this node has no such channel")]
    MissingChannel,
    #[error("this connection would make the sound feed back into itself")]
    Cycle,
    #[error("the audio thread has not taken the last changes yet")]
    Busy,
}

/// A processor in a [`Graph`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u64);

impl NodeId {
    /// Sound and MIDI that come into the graph. Its outputs are the graph's inputs.
    pub const INPUT: Self = Self(0);
    /// Sound and MIDI that leave the graph. Its inputs are the graph's outputs.
    pub const OUTPUT: Self = Self(1);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wire {
    Audio { from: usize, to: usize },
    Midi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Connection {
    from: NodeId,
    to: NodeId,
    wire: Wire,
}

#[derive(Clone, Copy, Debug)]
struct Info {
    layout: BusLayout,
    latency: u32,
    tail: Tail,
}

struct Model {
    nodes: BTreeMap<NodeId, Info>,
    connections: Vec<Connection>,
    /// Processors that the audio thread does not have yet.
    waiting: BTreeMap<NodeId, BoxedProcessor>,
    /// What the newest plan contains, for moving its contents on to the next.
    planned: Contents,
    setup: Option<ProcessSetup>,
    layout: BusLayout,
    latency: u32,
    next_id: u64,
}

#[derive(Clone, Default)]
struct Contents {
    nodes: Vec<NodeId>,
    delays: Vec<(Connection, u32)>,
}

/// Connects processors, and can change while audio runs.
///
/// Changes take effect together when you call [`Graph::update`]. Paths of different length are
/// delayed so that they line up again.
pub struct Graph {
    model: Arc<Mutex<Model>>,
    plans: Producer<Box<Plan>>,
    finished: Consumer<Box<Plan>>,
}

/// The half of a [`Graph`] that runs on the audio thread.
pub struct GraphProcessor {
    model: Arc<Mutex<Model>>,
    plans: Consumer<Box<Plan>>,
    finished: Producer<Box<Plan>>,
    plan: Box<Plan>,
}

fn lock(model: &Mutex<Model>) -> MutexGuard<'_, Model> {
    model.lock().unwrap_or_else(PoisonError::into_inner)
}

impl std::fmt::Debug for Graph {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let model = lock(&self.model);
        formatter
            .debug_struct("Graph")
            .field("nodes", &model.nodes.len())
            .field("connections", &model.connections)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for GraphProcessor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GraphProcessor")
            .field("latency", &self.plan.latency)
            .finish_non_exhaustive()
    }
}

impl Graph {
    /// Creates an empty graph with the channels of `layout`. It has no side-chain of its own.
    pub fn new(layout: BusLayout) -> (Self, GraphProcessor) {
        let (plans, new_plans) = spsc(PLANS);
        let (finished, old_plans) = spsc(PLANS);
        let model = Arc::new(Mutex::new(Model {
            nodes: BTreeMap::new(),
            connections: Vec::new(),
            waiting: BTreeMap::new(),
            planned: Contents::default(),
            setup: None,
            layout,
            latency: 0,
            next_id: 2,
        }));
        let graph = Self {
            model: Arc::clone(&model),
            plans,
            finished: old_plans,
        };
        let processor = GraphProcessor {
            model,
            plans: new_plans,
            finished,
            plan: Box::default(),
        };
        (graph, processor)
    }

    /// Adds a processor and prepares it if audio already runs.
    pub fn add(
        &mut self,
        mut processor: impl AudioProcessor,
        layout: BusLayout,
    ) -> Result<NodeId, PluginError> {
        let mut model = lock(&self.model);
        let mut info = Info {
            layout,
            latency: 0,
            tail: Tail::None,
        };
        if let Some(setup) = model.setup {
            info.prepare(&mut processor, setup)?;
        }
        let id = NodeId(model.next_id);
        model.next_id += 1;
        model.nodes.insert(id, info);
        model.waiting.insert(id, Box::new(processor));
        Ok(id)
    }

    /// Removes a processor and its connections.
    pub fn remove(&mut self, node: NodeId) -> Result<(), GraphError> {
        let mut model = lock(&self.model);
        model.nodes.remove(&node).ok_or(GraphError::MissingNode)?;
        model.waiting.remove(&node);
        let is_used = |connection: &Connection| connection.from == node || connection.to == node;
        model.connections.retain(|connection| !is_used(connection));
        Ok(())
    }

    /// Sends one channel to another. Several connections to one channel are mixed.
    ///
    /// The side-chain channels of a processor come after its main input channels.
    pub fn connect(
        &mut self,
        (from, from_channel): (NodeId, usize),
        (to, to_channel): (NodeId, usize),
    ) -> Result<(), GraphError> {
        self.add_connection(Connection {
            from,
            to,
            wire: Wire::Audio {
                from: from_channel,
                to: to_channel,
            },
        })
    }

    /// Connects every main channel that both nodes have.
    pub fn connect_all(&mut self, from: NodeId, to: NodeId) -> Result<(), GraphError> {
        let channels = {
            let model = lock(&self.model);
            let target = model.layout_of(to)?;
            let inputs = target.input.channels();
            model.outputs(from)?.min(inputs)
        };
        (0..channels).try_for_each(|channel| self.connect((from, channel), (to, channel)))
    }

    /// Sends the MIDI output of one node to another.
    pub fn connect_midi(&mut self, from: NodeId, to: NodeId) -> Result<(), GraphError> {
        self.add_connection(Connection {
            from,
            to,
            wire: Wire::Midi,
        })
    }

    fn add_connection(&mut self, new: Connection) -> Result<(), GraphError> {
        let mut model = lock(&self.model);
        let (outputs, inputs) = (model.outputs(new.from)?, model.inputs(new.to)?);
        if let Wire::Audio { from, to } = new.wire {
            if from >= outputs || to >= inputs {
                return Err(GraphError::MissingChannel);
            }
        }
        if model.reaches(new.to, new.from) {
            return Err(GraphError::Cycle);
        }
        if !model.connections.contains(&new) {
            model.connections.push(new);
        }
        Ok(())
    }

    /// Removes every connection between two nodes.
    pub fn disconnect(&mut self, from: NodeId, to: NodeId) {
        let is_between = |connection: &Connection| connection.from == from && connection.to == to;
        lock(&self.model)
            .connections
            .retain(|connection| !is_between(connection));
    }

    /// Makes the changes heard. [`GraphError::Busy`] means to try again a little later.
    ///
    /// Before audio runs there is nothing to do, and the changes wait for it.
    pub fn update(&mut self) -> Result<(), GraphError> {
        while self.finished.pop().is_some() {}
        let mut model = lock(&self.model);
        let Some(setup) = model.setup else {
            return Ok(());
        };
        if self.plans.free() == 0 {
            return Err(GraphError::Busy);
        }
        let plan = model.plan(setup);
        self.plans
            .push(Box::new(plan))
            .map_err(|_| GraphError::Busy)
    }

    /// The delay of the whole graph in samples, as of the last update.
    pub fn latency(&self) -> u32 {
        lock(&self.model).latency
    }
}

impl Info {
    fn prepare(
        &mut self,
        processor: &mut dyn AudioProcessor,
        setup: ProcessSetup,
    ) -> Result<(), PluginError> {
        processor.prepare(&ProcessSetup {
            layout: self.layout,
            ..setup
        })?;
        self.latency = processor.latency();
        self.tail = processor.tail();
        Ok(())
    }
}

impl Model {
    fn layout_of(&self, node: NodeId) -> Result<BusLayout, GraphError> {
        if node == NodeId::OUTPUT {
            return Ok(BusLayout {
                input: self.layout.output,
                ..self.layout
            });
        }
        let info = self.nodes.get(&node).ok_or(GraphError::MissingNode)?;
        Ok(info.layout)
    }

    fn inputs(&self, node: NodeId) -> Result<usize, GraphError> {
        let layout = self.layout_of(node)?;
        let sidechain = if node == NodeId::OUTPUT {
            0
        } else {
            layout.sidechain.channels()
        };
        Ok(layout.input.channels() + sidechain)
    }

    fn outputs(&self, node: NodeId) -> Result<usize, GraphError> {
        if node == NodeId::INPUT {
            return Ok(self.layout.input.channels());
        }
        let info = self.nodes.get(&node).ok_or(GraphError::MissingNode)?;
        Ok(info.layout.output.channels())
    }

    fn reaches(&self, from: NodeId, to: NodeId) -> bool {
        let mut open = vec![from];
        let mut seen = vec![from];
        while let Some(node) = open.pop() {
            if node == to {
                return true;
            }
            for connection in self.connections.iter().filter(|other| other.from == node) {
                if !seen.contains(&connection.to) {
                    seen.push(connection.to);
                    open.push(connection.to);
                }
            }
        }
        false
    }

    /// Every node after all the nodes it listens to, from the graph's input to its output.
    fn order(&self) -> Vec<NodeId> {
        let mut order = vec![NodeId::INPUT];
        let mut left: Vec<NodeId> = self.nodes.keys().copied().collect();
        while !left.is_empty() {
            let is_ready = |node: &NodeId| {
                let mut sources = self.connections.iter().filter(|other| other.to == *node);
                sources.all(|source| order.contains(&source.from))
            };
            let (ready, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(is_ready);
            assert!(!ready.is_empty(), "connections never form a cycle");
            order.extend(ready);
            left = rest;
        }
        order.push(NodeId::OUTPUT);
        order
    }

    /// Builds what the audio thread runs. Processors and delays that the last plan already has
    /// move over on the audio thread.
    fn plan(&mut self, setup: ProcessSetup) -> Plan {
        let order = self.order();
        let mut delay_after = vec![0u32; order.len()];
        let mut steps = Vec::with_capacity(order.len());
        let mut contents = Contents {
            nodes: order.clone(),
            delays: Vec::new(),
        };
        let mut adopted_processors = Vec::new();
        let mut adopted_delays = Vec::new();
        let mut lines = Vec::new();
        for (index, node) in order.iter().enumerate() {
            let connections = self.connections.iter().filter(|other| other.to == *node);
            let sources: Vec<(usize, Connection)> = connections
                .filter_map(|other| Some((order.iter().position(|id| *id == other.from)?, *other)))
                .collect();
            let arrival = sources.iter().map(|(source, _)| delay_after[*source]).max();
            let arrival = arrival.unwrap_or(0);
            let info = self.nodes.get(node);
            delay_after[index] = arrival + info.map_or(0, |info| info.latency);
            let inputs = sources.iter().map(|(source, connection)| {
                let wait = arrival - delay_after[*source];
                let line = (wait > 0).then(|| {
                    let key = (*connection, wait);
                    let mut old = self.planned.delays.iter();
                    if let Some(old) = old.position(|other| *other == key) {
                        adopted_delays.push((old, lines.len()));
                    }
                    contents.delays.push(key);
                    lines.push(Line::new(connection.wire, wait as usize, setup.max_frames));
                    lines.len() - 1
                });
                Input {
                    source: *source,
                    wire: connection.wire,
                    line,
                }
            });
            let inputs = inputs.collect();
            let processor = self.waiting.remove(node);
            if processor.is_none() {
                if let Some(old) = self.planned.nodes.iter().position(|other| other == node) {
                    adopted_processors.push((old, index));
                }
            }
            let (main, side) = match *node {
                NodeId::INPUT => (self.layout.input.channels(), 0),
                NodeId::OUTPUT => (self.layout.output.channels(), 0),
                _ => info.map_or((0, 0), |info| {
                    let layout = info.layout;
                    let main = layout.input.channels().max(layout.output.channels());
                    (main, layout.sidechain.channels())
                }),
            };
            steps.push(Step {
                processor,
                inputs,
                main_inputs: info.map_or(main, |info| info.layout.input.channels()),
                audio: AudioBuffer::new(main, setup.max_frames),
                sidechain: AudioBuffer::new(side, setup.max_frames),
                midi_in: EventBuffer::with_capacity(EVENTS),
                midi_out: EventBuffer::with_capacity(EVENTS),
            });
        }
        self.latency = delay_after.last().copied().unwrap_or(0);
        self.planned = contents;
        Plan {
            steps,
            lines,
            adopted_processors,
            adopted_delays,
            latency: self.latency,
            tail: self.tail(),
        }
    }

    fn tail(&self) -> Tail {
        let mut frames = 0u32;
        for info in self.nodes.values() {
            match info.tail {
                Tail::None => {}
                Tail::Frames(more) => frames = frames.saturating_add(more),
                Tail::Infinite => return Tail::Infinite,
            }
        }
        if frames == 0 {
            Tail::None
        } else {
            Tail::Frames(frames)
        }
    }
}

struct Input {
    source: usize,
    wire: Wire,
    line: Option<usize>,
}

struct Step {
    processor: Option<BoxedProcessor>,
    inputs: Vec<Input>,
    main_inputs: usize,
    audio: AudioBuffer<f32>,
    sidechain: AudioBuffer<f32>,
    midi_in: EventBuffer,
    midi_out: EventBuffer,
}

/// Holds one connection back so that it lines up with slower ones.
enum Line {
    Audio {
        history: Vec<f32>,
        position: usize,
        delayed: Vec<f32>,
    },
    Midi {
        wait: u64,
        now: u64,
        events: Vec<(u64, MidiEvent)>,
    },
}

impl Line {
    fn new(wire: Wire, wait: usize, max_frames: usize) -> Self {
        match wire {
            Wire::Audio { .. } => Self::Audio {
                history: vec![0.0; wait],
                position: 0,
                delayed: vec![0.0; max_frames],
            },
            Wire::Midi => Self::Midi {
                wait: wait as u64,
                now: 0,
                events: Vec::with_capacity(EVENTS),
            },
        }
    }

    fn reset(&mut self) {
        match self {
            Self::Audio { history, .. } => history.fill(0.0),
            Self::Midi { events, .. } => events.clear(),
        }
    }

    fn audio<'a>(&'a mut self, source: &'a [f32]) -> &'a [f32] {
        let Self::Audio {
            history,
            position,
            delayed,
        } = self
        else {
            return source;
        };
        for (output, input) in delayed.iter_mut().zip(source) {
            *output = std::mem::replace(&mut history[*position], *input);
            *position = (*position + 1) % history.len();
        }
        &delayed[..source.len()]
    }

    fn midi(&mut self, source: &EventBuffer, frames: usize, target: &mut EventBuffer) {
        let Self::Midi { wait, now, events } = self else {
            return;
        };
        for event in source.events() {
            if events.len() < events.capacity() {
                events.push((*now + u64::from(event.frame) + *wait, *event));
            }
        }
        let end = *now + frames as u64;
        events.retain(|(time, event)| {
            let is_due = *time < end;
            if is_due {
                target.push((*time - *now) as u32, event.packet);
            }
            !is_due
        });
        *now = end;
    }
}

#[derive(Default)]
struct Plan {
    steps: Vec<Step>,
    lines: Vec<Line>,
    adopted_processors: Vec<(usize, usize)>,
    adopted_delays: Vec<(usize, usize)>,
    latency: u32,
    tail: Tail,
}

impl Plan {
    fn adopt(&mut self, old: &mut Self) {
        for (from, to) in self.adopted_processors.drain(..) {
            std::mem::swap(
                &mut old.steps[from].processor,
                &mut self.steps[to].processor,
            );
        }
        for (from, to) in self.adopted_delays.drain(..) {
            std::mem::swap(&mut old.lines[from], &mut self.lines[to]);
        }
    }

    fn set_frames(&mut self, frames: usize) -> bool {
        self.steps.iter_mut().all(|step| {
            step.audio.set_frames(frames).is_ok() && step.sidechain.set_frames(frames).is_ok()
        })
    }

    fn run(&mut self, block: &mut ProcessBlock<'_>) {
        let frames = block.audio.frames();
        let last = self.steps.len() - 1;
        for index in 0..=last {
            let (before, rest) = self.steps.split_at_mut(index);
            let step = &mut rest[0];
            step.midi_out.clear();
            if index == 0 {
                let channels = step.audio.channel_count();
                for channel in 0..channels.min(block.audio.channel_count()) {
                    let target = step.audio.channel_mut(channel);
                    target.copy_from_slice(block.audio.channel(channel));
                }
                for event in block.midi_in.events() {
                    step.midi_out.push(event.frame, event.packet);
                }
                continue;
            }
            step.audio.clear();
            step.sidechain.clear();
            step.midi_in.clear();
            for input in &step.inputs {
                let source = &before[input.source];
                let line = input.line.map(|line| &mut self.lines[line]);
                match (input.wire, line) {
                    (Wire::Audio { from, to }, line) => {
                        let samples = source.audio.channel(from);
                        let samples = match line {
                            Some(line) => line.audio(samples),
                            None => samples,
                        };
                        let target = match to.checked_sub(step.main_inputs) {
                            Some(side) => step.sidechain.channel_mut(side),
                            None => step.audio.channel_mut(to),
                        };
                        vector::add(target, samples);
                    }
                    (Wire::Midi, Some(line)) => {
                        line.midi(&source.midi_out, frames, &mut step.midi_in);
                    }
                    (Wire::Midi, None) => {
                        for event in source.midi_out.events() {
                            step.midi_in.push(event.frame, event.packet);
                        }
                    }
                }
            }
            if let Some(processor) = &mut step.processor {
                let sidechain: &dyn Channels<f32> = &step.sidechain;
                processor.process(&mut ProcessBlock {
                    audio: &mut step.audio,
                    sidechain: (sidechain.channel_count() > 0).then_some(sidechain),
                    midi_in: &step.midi_in,
                    midi_out: &mut step.midi_out,
                    modulations: &[],
                    ended_notes: &mut *block.ended_notes,
                    workers: block.workers,
                    workgroup: block.workgroup,
                    transport: block.transport,
                });
            }
        }
        block.audio.copy_from(&self.steps[last].audio);
        for event in self.steps[last].midi_in.events() {
            block.midi_out.push(event.frame, event.packet);
        }
    }
}

impl GraphProcessor {
    fn take_plans(&mut self) {
        while self.finished.free() > 0 {
            let Some(mut plan) = self.plans.pop() else {
                return;
            };
            plan.adopt(&mut self.plan);
            let old = std::mem::replace(&mut self.plan, plan);
            let _ = self.finished.push(old);
        }
    }
}

impl AudioProcessor for GraphProcessor {
    fn prepare(&mut self, setup: &ProcessSetup) -> Result<(), PluginError> {
        let model = Arc::clone(&self.model);
        let mut model = lock(&model);
        while let Some(mut plan) = self.plans.pop() {
            plan.adopt(&mut self.plan);
            self.plan = plan;
        }
        let planned = std::mem::take(&mut model.planned);
        for (node, step) in planned.nodes.iter().zip(&mut self.plan.steps) {
            if let Some(processor) = step.processor.take() {
                if model.nodes.contains_key(node) {
                    model.waiting.insert(*node, processor);
                }
            }
        }
        *self.plan = Plan::default();
        model.setup = None;
        let Model { nodes, waiting, .. } = &mut *model;
        for (node, processor) in waiting {
            if let Some(info) = nodes.get_mut(node) {
                info.prepare(&mut **processor, *setup)?;
            }
        }
        model.setup = Some(*setup);
        *self.plan = model.plan(*setup);
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) {
        self.take_plans();
        if self.plan.steps.is_empty() || !self.plan.set_frames(block.audio.frames()) {
            block.audio.clear();
            return;
        }
        self.plan.run(block);
    }

    fn reset(&mut self) {
        for step in &mut self.plan.steps {
            if let Some(processor) = &mut step.processor {
                processor.reset();
            }
        }
        for line in &mut self.plan.lines {
            line.reset();
        }
    }

    fn release(&mut self) {
        for step in &mut self.plan.steps {
            if let Some(processor) = &mut step.processor {
                processor.release();
            }
        }
    }

    fn latency(&self) -> u32 {
        self.plan.latency
    }

    fn tail(&self) -> Tail {
        self.plan.tail
    }
}
