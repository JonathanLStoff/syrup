use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fmt::Write;

use syrup_audio_basics::{ChannelSet, Speaker};
use syrup_audio_processors_headless::{
    BusLayout, ParamKind, ParamSpec, ParamStore, Plugin, PluginDescriptor, PluginKind,
};

use super::Registration;
use super::ports::{Port, PortMap, symbol, symbols, to_port};
use crate::editor::has_editor;

/// `cargo syrup` puts the name of the library here.
const BINARY: &str = "@BINARY@";
/// `cargo syrup` puts the name of the file with the details here.
const DETAILS: &str = "@DETAILS@";

/// Room for a whole system exclusive message.
const EVENT_BYTES: usize = 1 << 17;

const PREFIXES: &str = "\
@prefix atom: <http://lv2plug.in/ns/ext/atom#> .
@prefix bufs: <http://lv2plug.in/ns/ext/buf-size#> .
@prefix doap: <http://usefulinc.com/ns/doap#> .
@prefix foaf: <http://xmlns.com/foaf/0.1/> .
@prefix lv2: <http://lv2plug.in/ns/lv2core#> .
@prefix midi: <http://lv2plug.in/ns/ext/midi#> .
@prefix opts: <http://lv2plug.in/ns/ext/options#> .
@prefix pg: <http://lv2plug.in/ns/ext/port-groups#> .
@prefix pprops: <http://lv2plug.in/ns/ext/port-props#> .
@prefix rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
@prefix rsz: <http://lv2plug.in/ns/ext/resize-port#> .
@prefix state: <http://lv2plug.in/ns/ext/state#> .
@prefix time: <http://lv2plug.in/ns/ext/time#> .
@prefix ui: <http://lv2plug.in/ns/extensions/ui#> .
@prefix units: <http://lv2plug.in/ns/extensions/units#> .
@prefix urid: <http://lv2plug.in/ns/ext/urid#> .
@prefix work: <http://lv2plug.in/ns/ext/worker#> .
";

fn layout_name(layout: BusLayout) -> String {
    let sidechain = match layout.sidechain {
        ChannelSet::Disabled => String::new(),
        channels => format!(" with {channels} sidechain"),
    };
    if layout.input == layout.output || layout.input == ChannelSet::Disabled {
        format!("{}{sidechain}", layout.output)
    } else {
        format!("{} to {}{sidechain}", layout.input, layout.output)
    }
}

/// The name that hosts store in projects. The ports of an LV2 plugin never change, so each layout
/// is a plugin of its own.
pub(super) fn plugin_uri(descriptor: &PluginDescriptor, layout: BusLayout) -> String {
    let mut uri = "urn:syrup:".to_owned();
    for byte in descriptor.id.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._".contains(&byte) {
            uri.push(byte.into());
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    if layout != descriptor.layout {
        let _ = write!(uri, ":{}", symbol(&layout_name(layout)).to_lowercase());
    }
    uri
}

pub(super) fn ui_uri(descriptor: &PluginDescriptor) -> String {
    format!("{}#ui", plugin_uri(descriptor, descriptor.layout))
}

/// A text as Turtle writes it.
fn quoted(text: &str) -> String {
    let mut quoted = "\"".to_owned();
    for letter in text.chars() {
        match letter {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            letter if letter.is_control() => quoted.push(' '),
            letter => quoted.push(letter),
        }
    }
    quoted.push('"');
    quoted
}

/// LV2 has two numbers where others have three, and an odd first one means an unfinished release.
fn versions(version: &str) -> (u32, u32) {
    let mut parts = version
        .split(['.', '-', '+'])
        .map(|part| part.parse().unwrap_or(0));
    let mut next = || parts.next().unwrap_or(0_u32);
    let (major, minor, micro) = (next(), next(), next());
    let minor = major.saturating_mul(1000).saturating_add(minor);
    (minor.saturating_mul(2), micro)
}

const fn ui_class() -> &'static str {
    if cfg!(windows) {
        "ui:WindowsUI"
    } else if cfg!(target_vendor = "apple") {
        "ui:CocoaUI"
    } else {
        "ui:X11UI"
    }
}

pub(super) fn manifest<P: Plugin>() -> Option<String> {
    let descriptor = P::descriptor();
    let (_, mut plugin) = create::<P>()?;
    let (minor, micro) = versions(&descriptor.version);
    let mut text = String::new();
    for layout in descriptor.layouts() {
        let uri = plugin_uri(&descriptor, layout);
        let _ = writeln!(
            text,
            "\n<{uri}>\n\ta lv2:Plugin ;\n\tlv2:binary <{BINARY}> ;\n\tlv2:minorVersion {minor} \
             ;\n\tlv2:microVersion {micro} ;\n\trdfs:seeAlso <{DETAILS}> ."
        );
    }
    if has_editor(&mut plugin) {
        let _ = writeln!(
            text,
            "\n<{}>\n\ta {} ;\n\tui:binary <{BINARY}> ;\n\trdfs:seeAlso <{DETAILS}> .",
            ui_uri(&descriptor),
            ui_class()
        );
    }
    Some(text)
}

fn create<P: Plugin>() -> Option<(ParamStore, P)> {
    match ParamStore::new(P::params()) {
        Ok(params) => {
            let plugin = P::new(&params);
            Some((params, plugin))
        }
        Err(error) => {
            eprintln!("SYRUP cannot create the plugin: {error}");
            None
        }
    }
}

fn speakers(channels: ChannelSet) -> Vec<&'static str> {
    let speakers = match channels {
        ChannelSet::Mono => return vec!["pg:center"],
        ChannelSet::Stereo => return vec!["pg:left", "pg:right"],
        ChannelSet::Speakers(set) => set,
        _ => return Vec::new(),
    };
    let names = speakers.iter().map(|speaker| match speaker {
        Speaker::Left => "pg:left",
        Speaker::Right => "pg:right",
        Speaker::Centre => "pg:center",
        Speaker::Lfe => "pg:lowFrequencyEffects",
        Speaker::LeftSurround => "pg:rearLeft",
        Speaker::RightSurround => "pg:rearRight",
        Speaker::LeftCentre => "pg:centerLeft",
        Speaker::RightCentre => "pg:centerRight",
        Speaker::CentreSurround => "pg:rearCenter",
        Speaker::LeftSide => "pg:sideLeft",
        Speaker::RightSide => "pg:sideRight",
        _ => "",
    });
    names.collect()
}

fn unit(unit: &str) -> Option<String> {
    let unit = unit.trim();
    let known = match unit.to_lowercase().as_str() {
        "" => return None,
        "db" => "units:db",
        "hz" => "units:hz",
        "khz" => "units:khz",
        "ms" => "units:ms",
        "s" | "sec" => "units:s",
        "%" => "units:pc",
        "st" | "semitones" => "units:semitone12TET",
        "ct" | "cents" => "units:cent",
        "bpm" => "units:bpm",
        "°" => "units:degree",
        "oct" | "octaves" => "units:oct",
        _ => {
            return Some(format!(
                "[\n\t\t\ta units:Unit ;\n\t\t\trdfs:label {} ;\n\t\t\tunits:symbol {0} \
                 ;\n\t\t\tunits:render {}\n\t\t]",
                quoted(unit),
                quoted(&format!("%f {}", unit.replace('%', "%%")))
            ));
        }
    };
    Some(known.to_owned())
}

/// One port, with a list of what it has.
struct PortText(Vec<String>);

impl PortText {
    fn new(kinds: &str, index: usize, symbol: &str, name: &str) -> Self {
        Self(vec![
            format!("a {kinds}"),
            format!("lv2:index {index}"),
            format!("lv2:symbol {}", quoted(symbol)),
            format!("lv2:name {}", quoted(name)),
        ])
    }

    fn add(&mut self, text: impl Into<String>) {
        self.0.push(text.into());
    }

    fn finish(self) -> String {
        format!("[\n\t\t{}\n\t]", self.0.join(" ;\n\t\t"))
    }
}

struct Details<'a> {
    uri: String,
    descriptor: &'a PluginDescriptor,
    layout: BusLayout,
    params: &'a ParamStore,
    symbols: Vec<String>,
}

impl Details<'_> {
    fn audio(&self, index: usize, port: Port) -> String {
        let (kind, symbol, name, group, channels, channel) = match port {
            Port::Input(channel) => ("Input", "in", "In", "input", self.layout.input, channel),
            Port::Output(channel) => (
                "Output",
                "out",
                "Out",
                "output",
                self.layout.output,
                channel,
            ),
            Port::Sidechain(channel) => (
                "Input",
                "sidechain",
                "Sidechain",
                "sidechain",
                self.layout.sidechain,
                channel,
            ),
            _ => return String::new(),
        };
        let number = channel + 1;
        let mut text = PortText::new(
            &format!("lv2:{kind}Port , lv2:AudioPort"),
            index,
            &format!("{symbol}_{number}"),
            &format!("{name} {number}"),
        );
        text.add(format!("pg:group <{}#{group}>", self.uri));
        if let Some(speaker) = speakers(channels)
            .get(channel)
            .filter(|name| !name.is_empty())
        {
            text.add(format!("lv2:designation {speaker}"));
        }
        if matches!(port, Port::Sidechain(_)) {
            text.add("lv2:portProperty lv2:connectionOptional , lv2:isSideChain");
        }
        text.finish()
    }

    fn events(&self, index: usize, is_input: bool) -> String {
        let (kind, symbol, name) = if is_input {
            ("Input", "events_in", "Events In")
        } else {
            ("Output", "events_out", "Events Out")
        };
        let kinds = format!("lv2:{kind}Port , atom:AtomPort");
        let mut text = PortText::new(&kinds, index, symbol, name);
        let has_notes = if is_input {
            self.descriptor.midi_input
        } else {
            self.descriptor.midi_output
        };
        text.add("atom:bufferType atom:Sequence");
        if has_notes {
            text.add("atom:supports midi:MidiEvent");
        }
        text.add(if is_input {
            "atom:supports time:Position"
        } else {
            "atom:supports state:StateChanged"
        });
        text.add("lv2:designation lv2:control");
        text.add("lv2:portProperty lv2:connectionOptional");
        if has_notes {
            text.add(format!("rsz:minimumSize {EVENT_BYTES}"));
        }
        text.finish()
    }

    fn param(&self, port: usize, index: usize) -> String {
        let spec = self.params.spec(index);
        let name = if spec.bypass { "Enabled" } else { &spec.name };
        let kinds = "lv2:InputPort , lv2:ControlPort";
        let mut text = PortText::new(kinds, port, &self.symbols[index], name);
        let is_whole = spec.is_stepped();
        let number = |value: f64| {
            let value = to_port(self.params, index, value);
            if is_whole {
                format!("{value:.0}")
            } else {
                format!("{value:?}")
            }
        };
        let (least, most) = spec.range();
        let (least, most) = if spec.bypass {
            (most, least)
        } else {
            (least, most)
        };
        text.add(format!("lv2:default {}", number(spec.default)));
        text.add(format!("lv2:minimum {}", number(least)));
        text.add(format!("lv2:maximum {}", number(most)));
        if spec.bypass {
            text.add("lv2:designation lv2:enabled");
        }
        let properties = properties(spec);
        if !properties.is_empty() {
            text.add(format!("lv2:portProperty {}", properties.join(" , ")));
        }
        if let ParamKind::Choice(names) = &spec.kind {
            let points = names.iter().enumerate().map(|(index, name)| {
                format!("[ rdfs:label {} ; rdf:value {index} ]", quoted(name))
            });
            let points: Vec<_> = points.collect();
            text.add(format!("lv2:scalePoint {}", points.join(" , ")));
        }
        if let Some(unit) = unit(&spec.unit) {
            text.add(format!("units:unit {unit}"));
        }
        if !spec.group.is_empty() {
            text.add(format!("pg:group <{}>", self.group_uri(&spec.group)));
        }
        text.finish()
    }

    fn group_uri(&self, group: &str) -> String {
        format!("{}#group_{}", self.uri, symbol(group))
    }

    fn port(&self, index: usize, port: Port) -> String {
        match port {
            Port::Input(_) | Port::Output(_) | Port::Sidechain(_) => self.audio(index, port),
            Port::EventsIn => self.events(index, true),
            Port::EventsOut => self.events(index, false),
            Port::Latency => {
                let kinds = "lv2:OutputPort , lv2:ControlPort";
                let mut text = PortText::new(kinds, index, "latency", "Latency");
                text.add("lv2:designation lv2:latency");
                text.add(
                    "lv2:portProperty lv2:reportsLatency , lv2:connectionOptional , \
                     lv2:integer , pprops:notOnGUI",
                );
                text.add("units:unit units:frame");
                text.finish()
            }
            Port::Param(param) => self.param(index, param),
        }
    }

    fn groups(&self) -> String {
        let mut text = String::new();
        for (channels, kind, symbol, name) in [
            (self.layout.input, "Input", "input", "Input"),
            (self.layout.output, "Output", "output", "Output"),
            (self.layout.sidechain, "Input", "sidechain", "Sidechain"),
        ] {
            let shape = match channels {
                ChannelSet::Disabled => continue,
                ChannelSet::Mono => ", pg:MonoGroup ",
                ChannelSet::Stereo => ", pg:StereoGroup ",
                ChannelSet::SURROUND_5_1 => ", pg:FivePointOneGroup ",
                ChannelSet::SURROUND_7_1 => ", pg:SevenPointOneGroup ",
                _ => "",
            };
            let of_main = if symbol == "sidechain" && self.layout.input != ChannelSet::Disabled {
                format!(" ;\n\tpg:sideChainOf <{}#input>", self.uri)
            } else {
                String::new()
            };
            let _ = writeln!(
                text,
                "\n<{}#{symbol}>\n\ta pg:{kind}Group {shape};\n\tlv2:symbol \"{symbol}\" \
                 ;\n\tlv2:name \"{name}\"{of_main} .",
                self.uri
            );
        }
        let names = (0..self.params.len()).map(|index| &self.params.spec(index).group);
        let groups: BTreeMap<_, _> = names
            .filter(|name| !name.is_empty())
            .map(|name| (self.group_uri(name), name))
            .collect();
        for (uri, name) in groups {
            let _ = writeln!(
                text,
                "\n<{uri}>\n\ta pg:InputGroup ;\n\tlv2:symbol {} ;\n\tlv2:name {} .",
                quoted(&symbol(name)),
                quoted(name)
            );
        }
        text
    }

    fn whole(&self, has_editor: bool) -> String {
        let descriptor = self.descriptor;
        let class = match descriptor.kind {
            PluginKind::Effect => "",
            PluginKind::Instrument => " , lv2:InstrumentPlugin",
            PluginKind::NoteEffect => " , lv2:MIDIPlugin",
            PluginKind::Analyzer => " , lv2:AnalyserPlugin",
        };
        let name = if self.layout == descriptor.layout {
            descriptor.name.clone()
        } else {
            format!("{} ({})", descriptor.name, layout_name(self.layout))
        };
        let page = if descriptor.url.is_empty() {
            String::new()
        } else {
            format!(" ; foaf:homepage {}", quoted(&descriptor.url))
        };
        let mut parts = vec![
            format!("a lv2:Plugin{class} , doap:Project"),
            format!("doap:name {}", quoted(&name)),
            format!(
                "doap:maintainer [ a foaf:Organization ; foaf:name {}{page} ]",
                quoted(&descriptor.vendor)
            ),
        ];
        if !descriptor.description.is_empty() {
            parts.push(format!("rdfs:comment {}", quoted(&descriptor.description)));
        }
        parts.push("lv2:requiredFeature urid:map".to_owned());
        parts.push(
            "lv2:optionalFeature lv2:hardRTCapable , opts:options , work:schedule".to_owned(),
        );
        parts.push("lv2:extensionData state:interface , work:interface".to_owned());
        parts.push("opts:supportedOption bufs:maxBlockLength".to_owned());
        if self.layout.input != ChannelSet::Disabled {
            parts.push(format!("pg:mainInput <{}#input>", self.uri));
        }
        if self.layout.output != ChannelSet::Disabled {
            parts.push(format!("pg:mainOutput <{}#output>", self.uri));
        }
        if has_editor {
            parts.push(format!("ui:ui <{}>", ui_uri(descriptor)));
        }
        let map = PortMap::new(self.layout);
        let ports =
            (0..map.param(self.params.len())).map(|index| self.port(index, map.find(index)));
        let ports: Vec<_> = ports.collect();
        parts.push(format!("lv2:port {}", ports.join(" , ")));
        format!(
            "\n<{}>\n\t{} .\n{}",
            self.uri,
            parts.join(" ;\n\t"),
            self.groups()
        )
    }
}

fn properties(spec: &ParamSpec) -> Vec<&'static str> {
    let mut properties = Vec::new();
    match &spec.kind {
        ParamKind::Float { .. } => {}
        ParamKind::Int { .. } => properties.push("lv2:integer"),
        ParamKind::Bool => properties.push("lv2:toggled"),
        ParamKind::Choice(_) => properties.extend(["lv2:integer", "lv2:enumeration"]),
    }
    if !spec.automatable {
        properties.push("pprops:notAutomatic");
    }
    if spec.hidden {
        properties.push("pprops:notOnGUI");
    }
    if spec.restarts {
        properties.push("pprops:causesArtifacts");
        properties.push("pprops:expensive");
    }
    properties
}

pub(super) fn details<P: Plugin>() -> Option<String> {
    let descriptor = P::descriptor();
    let (params, mut plugin) = create::<P>()?;
    let editor = plugin.editor().map(|editor| editor.can_resize());
    let has_editor = has_editor(&mut plugin);
    let mut text = String::new();
    for layout in descriptor.layouts() {
        let details = Details {
            uri: plugin_uri(&descriptor, layout),
            descriptor: &descriptor,
            layout,
            symbols: symbols(&params),
            params: &params,
        };
        text.push_str(&details.whole(has_editor));
    }
    if has_editor {
        let fixed = if editor == Some(false) {
            " , ui:noUserResize"
        } else {
            ""
        };
        let _ = writeln!(
            text,
            "\n<{}>\n\ta {} ;\n\tlv2:requiredFeature ui:parent , ui:idleInterface , \
             <http://lv2plug.in/ns/ext/instance-access> ;\n\tlv2:optionalFeature ui:resize , \
             ui:touch , urid:map , opts:options{fixed} ;\n\tlv2:extensionData ui:idleInterface , \
             ui:resize ;\n\topts:supportedOption ui:scaleFactor .",
            ui_uri(&descriptor),
            ui_class()
        );
    }
    Some(text)
}

/// Writes a file of the bundle for `cargo syrup`.
///
/// # Safety
///
/// `write` must accept `target`.
pub unsafe fn write_file(
    plugins: &[Registration],
    is_manifest: bool,
    target: *mut c_void,
    write: crate::WriteText,
) {
    let parts = plugins.iter().map(|plugin| {
        if is_manifest {
            (plugin.manifest)()
        } else {
            (plugin.details)()
        }
    });
    let Some(parts) = parts.collect::<Option<String>>() else {
        return;
    };
    for text in [PREFIXES, &parts] {
        // SAFETY: the caller promises that `write` accepts the target.
        unsafe { write(target, text.as_ptr(), text.len()) };
    }
}
