use syrup_audio_basics::{Channels, ChannelsMut};
use syrup_rt::Workgroup;

/// The audio that will run.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamInfo {
    pub sample_rate: f64,
    /// No block is longer. Many are shorter.
    pub max_frames: usize,
    pub inputs: usize,
    pub outputs: usize,
    pub input_name: Option<String>,
    pub output_name: Option<String>,
    /// The workgroup of the audio thread, on macOS.
    pub workgroup: Option<Workgroup>,
}

/// Makes the sound for a device.
pub trait AudioCallback: Send {
    /// Comes before the first block and whenever the device changes. It may allocate.
    fn prepare(&mut self, info: &StreamInfo);

    /// Runs on the audio thread and must not allocate, lock or block. `output` is silent at first.
    fn process(&mut self, input: &dyn Channels<f32>, output: &mut dyn ChannelsMut<f32>);
}
