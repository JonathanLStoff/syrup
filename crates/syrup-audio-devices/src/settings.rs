use syrup_core::json::{Value, json};

/// Which device to use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DeviceChoice {
    Off,
    /// The one that the system uses, also after the user changes it there.
    #[default]
    Default,
    /// One device. While it is missing, the default takes its place.
    Device {
        id: String,
        name: String,
    },
}

/// What the user chose. `None` stands for the device's own preference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioSettings {
    /// A name from [`systems`](crate::systems), such as WASAPI or ASIO.
    pub system: Option<String>,
    pub output: DeviceChoice,
    /// Off at first, because a microphone near loudspeakers can howl.
    pub input: DeviceChoice,
    pub sample_rate: Option<u32>,
    pub buffer_frames: Option<u32>,
    pub output_channels: Option<u16>,
    pub input_channels: Option<u16>,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            system: None,
            output: DeviceChoice::Default,
            input: DeviceChoice::Off,
            sample_rate: None,
            buffer_frames: None,
            output_channels: None,
            input_channels: None,
        }
    }
}

impl DeviceChoice {
    fn to_json(&self) -> Value {
        match self {
            Self::Off => Value::Null,
            Self::Default => "default".into(),
            Self::Device { id, name } => json!({ "id": id, "name": name }),
        }
    }

    fn from_json(value: &Value) -> Option<Self> {
        match value {
            Value::Null => Some(Self::Off),
            Value::String(text) if text == "default" => Some(Self::Default),
            _ => Some(Self::Device {
                id: value.get("id")?.as_str()?.to_owned(),
                name: value.get("name")?.as_str()?.to_owned(),
            }),
        }
    }
}

impl AudioSettings {
    pub fn to_json(&self) -> Value {
        json!({
            "system": self.system,
            "output": self.output.to_json(),
            "input": self.input.to_json(),
            "sampleRate": self.sample_rate,
            "bufferFrames": self.buffer_frames,
            "outputChannels": self.output_channels,
            "inputChannels": self.input_channels,
        })
    }

    /// Reads saved settings. Parts that are missing or damaged get their defaults.
    pub fn from_json(value: &Value) -> Self {
        let default = Self::default();
        let number = |name: &str| u32::try_from(value.get(name)?.as_u64()?).ok();
        let positive = |name: &str| number(name).filter(|number| *number > 0);
        let channels = |name: &str| u16::try_from(positive(name)?).ok();
        let choice = |name: &str| DeviceChoice::from_json(value.get(name)?);
        Self {
            system: value
                .get("system")
                .and_then(Value::as_str)
                .map(str::to_owned),
            output: choice("output").unwrap_or(default.output),
            input: choice("input").unwrap_or(default.input),
            sample_rate: positive("sampleRate"),
            buffer_frames: positive("bufferFrames"),
            output_channels: channels("outputChannels"),
            input_channels: channels("inputChannels"),
        }
    }
}
