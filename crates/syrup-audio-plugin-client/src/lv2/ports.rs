use std::collections::HashSet;

use syrup_audio_processors_headless::{BusLayout, ParamStore};

/// What each port of a plugin is for. The numbers of ports follow the order here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Port {
    Input(usize),
    Sidechain(usize),
    Output(usize),
    EventsIn,
    EventsOut,
    Latency,
    Param(usize),
}

#[derive(Clone, Copy)]
pub(super) struct PortMap {
    input: usize,
    sidechain: usize,
    output: usize,
}

impl PortMap {
    pub(super) fn new(layout: BusLayout) -> Self {
        Self {
            input: layout.input.channels(),
            sidechain: layout.sidechain.channels(),
            output: layout.output.channels(),
        }
    }

    fn audio(&self) -> usize {
        self.input + self.sidechain + self.output
    }

    pub(super) fn find(&self, port: usize) -> Port {
        if port < self.input {
            Port::Input(port)
        } else if port < self.input + self.sidechain {
            Port::Sidechain(port - self.input)
        } else if port < self.audio() {
            Port::Output(port - self.input - self.sidechain)
        } else {
            match port - self.audio() {
                0 => Port::EventsIn,
                1 => Port::EventsOut,
                2 => Port::Latency,
                param => Port::Param(param - 3),
            }
        }
    }

    pub(super) fn param(&self, index: usize) -> usize {
        self.audio() + 3 + index
    }
}

/// Names of ports that hosts store in projects. LV2 allows only letters, digits and underscores.
pub(super) fn symbols(params: &ParamStore) -> Vec<String> {
    let mut used: HashSet<String> = ["events_in", "events_out", "latency"]
        .map(str::to_owned)
        .into();
    (0..params.len())
        .map(|index| {
            let id = &params.spec(index).id;
            let mut symbol = symbol(id);
            let is_audio = ["in_", "out_", "sidechain_"]
                .iter()
                .any(|start| symbol.starts_with(start));
            if symbol != *id || is_audio || used.contains(&symbol) {
                symbol.push_str(&format!("_{:08x}", params.host_id(index)));
            }
            used.insert(symbol.clone());
            symbol
        })
        .collect()
}

pub(super) fn symbol(text: &str) -> String {
    let replace = |letter: char| {
        if letter.is_ascii_alphanumeric() {
            letter
        } else {
            '_'
        }
    };
    let mut symbol: String = text.chars().map(replace).collect();
    if !symbol.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_') {
        symbol.insert(0, '_');
    }
    symbol
}

/// Hosts turn a plugin off through a port that says whether it is on.
pub(super) fn to_port(params: &ParamStore, index: usize, value: f64) -> f32 {
    if params.spec(index).bypass {
        1.0 - value as f32
    } else {
        value as f32
    }
}

pub(super) fn from_port(params: &ParamStore, index: usize, value: f32) -> f64 {
    if params.spec(index).bypass {
        f64::from(u8::from(value <= 0.0))
    } else {
        f64::from(value)
    }
}
