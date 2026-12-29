use syrup_audio_basics::{Channels, ChannelsMut, Sample};

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum DspError {
    #[error("sample rate {0} is not a positive number")]
    SampleRate(f64),
    #[error("{name} is {value}, outside its valid range")]
    Parameter { name: &'static str, value: f64 },
}

/// What a processor must be ready for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcessSpec {
    pub sample_rate: f64,
    /// The largest block that will be processed. Smaller blocks, including empty ones, are allowed.
    pub max_frames: usize,
    pub channels: usize,
}

impl ProcessSpec {
    pub fn new(sample_rate: f64, max_frames: usize, channels: usize) -> Result<Self, DspError> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(DspError::SampleRate(sample_rate));
        }
        Ok(Self {
            sample_rate,
            max_frames,
            channels,
        })
    }
}

/// One block of audio on its way through a chain of processors.
pub struct ProcessContext<'a, S: Sample> {
    input: Option<&'a dyn Channels<S>>,
    output: &'a mut dyn ChannelsMut<S>,
}

impl<S: Sample> core::fmt::Debug for ProcessContext<'_, S> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("ProcessContext")
            .field("channels", &self.output.channel_count())
            .field("frames", &self.output.frames())
            .finish_non_exhaustive()
    }
}

impl<'a, S: Sample> ProcessContext<'a, S> {
    /// Processes audio in place.
    pub fn replacing(block: &'a mut dyn ChannelsMut<S>) -> Self {
        Self {
            input: None,
            output: block,
        }
    }

    /// Reads from `input` and writes to `output`.
    pub fn non_replacing(input: &'a dyn Channels<S>, output: &'a mut dyn ChannelsMut<S>) -> Self {
        Self {
            input: Some(input),
            output,
        }
    }

    /// The audio to process in place. A separate input is copied in on the first call.
    pub fn block(&mut self) -> &mut dyn ChannelsMut<S> {
        if let Some(input) = self.input.take() {
            self.output.copy_from(input);
        }
        self.output
    }
}

/// A real-time audio processor.
///
/// `prepare` may allocate. `process` and `reset` must not allocate, lock or block.
pub trait Processor<S: Sample>: Send {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError>;
    fn process(&mut self, context: &mut ProcessContext<'_, S>);
    fn reset(&mut self);

    /// Added delay in samples.
    fn latency(&self) -> usize {
        0
    }
}

impl<S: Sample> Processor<S> for Vec<Box<dyn Processor<S>>> {
    fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
        self.iter_mut()
            .try_for_each(|processor| processor.prepare(spec))
    }

    fn process(&mut self, context: &mut ProcessContext<'_, S>) {
        context.block();
        for processor in self {
            processor.process(context);
        }
    }

    fn reset(&mut self) {
        for processor in self {
            processor.reset();
        }
    }

    fn latency(&self) -> usize {
        self.iter().map(|processor| processor.latency()).sum()
    }
}

macro_rules! chain {
    ($($name:ident $index:tt),+) => {
        impl<S: Sample, $($name: Processor<S>),+> Processor<S> for ($($name,)+) {
            fn prepare(&mut self, spec: ProcessSpec) -> Result<(), DspError> {
                $(self.$index.prepare(spec)?;)+
                Ok(())
            }

            fn process(&mut self, context: &mut ProcessContext<'_, S>) {
                $(self.$index.process(context);)+
            }

            fn reset(&mut self) {
                $(self.$index.reset();)+
            }

            fn latency(&self) -> usize {
                0 $(+ self.$index.latency())+
            }
        }
    };
}

chain!(A 0);
chain!(A 0, B 1);
chain!(A 0, B 1, C 2);
chain!(A 0, B 1, C 2, D 3);
chain!(A 0, B 1, C 2, D 3, E 4);
chain!(A 0, B 1, C 2, D 3, E 4, F 5);
chain!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
chain!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
