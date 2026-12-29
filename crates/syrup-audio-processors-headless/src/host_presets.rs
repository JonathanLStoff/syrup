//! Reads and writes the preset files of hosts: `.vstpreset` for VST3 and `.aupreset` for Audio
//! Units. Unlike [`PresetManager`](crate::PresetManager), they hold everything a session holds.

use syrup_core::xml::{Element, Limits, Node, parse};

use crate::{
    AuIds, ParamStore, Plugin, PluginDescriptor, PluginError, PluginKind, StateError, load_state,
    save_state,
};

const VST3_MAGIC: &[u8] = b"VST3";
const VST3_HEADER: usize = 48;
const VST3_VERSION: u32 = 1;
const VST3_LIST: &[u8] = b"List";
/// The state of the audio half of a VST3 plugin, where SYRUP keeps everything.
const VST3_STATE: &[u8] = b"Comp";

#[derive(Debug, thiserror::Error)]
pub enum HostPresetError {
    #[error("this is not a preset file for VST3 or Audio Unit hosts")]
    NotPreset,
    #[error("the preset file is damaged or cut short")]
    Damaged,
    #[error("this preset belongs to another plugin")]
    OtherPlugin,
    #[error("the plugin has no Audio Unit codes")]
    NoAuIds,
    #[error(transparent)]
    State(#[from] StateError),
    #[error("the plugin cannot use this preset: {0}")]
    Plugin(PluginError),
}

/// The number that identifies a plugin in VST3, made from its permanent text id.
pub fn vst3_class_number(plugin_id: &str) -> u128 {
    plugin_id.bytes().fold(
        0x6C62_272E_07BB_0142_62B8_2175_6295_C58D_u128,
        |hash, byte| {
            (hash ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013B)
        },
    )
}

/// The four letters that tell an Audio Unit host what a plugin does.
pub fn au_component_type(descriptor: &PluginDescriptor) -> &'static [u8; 4] {
    match descriptor.kind {
        PluginKind::Instrument => b"aumu",
        PluginKind::NoteEffect => b"aumi",
        PluginKind::Effect | PluginKind::Analyzer if descriptor.midi_input => b"aumf",
        PluginKind::Effect | PluginKind::Analyzer => b"aufx",
    }
}

/// Saves the sound of a plugin as a `.vstpreset` file.
pub fn save_vst3_preset<P: Plugin>(plugin: &P, params: &ParamStore) -> Vec<u8> {
    let state = save_state(params, &plugin.save_extra());
    let end = (VST3_HEADER + state.len()) as u64;
    let mut file = Vec::with_capacity(VST3_HEADER + state.len() + 28);
    file.extend_from_slice(VST3_MAGIC);
    file.extend_from_slice(&VST3_VERSION.to_le_bytes());
    let class = format!("{:032X}", vst3_class_number(&P::descriptor().id));
    file.extend_from_slice(class.as_bytes());
    file.extend_from_slice(&end.to_le_bytes());
    file.extend_from_slice(&state);
    file.extend_from_slice(VST3_LIST);
    file.extend_from_slice(&1_u32.to_le_bytes());
    file.extend_from_slice(VST3_STATE);
    file.extend_from_slice(&(VST3_HEADER as u64).to_le_bytes());
    file.extend_from_slice(&(state.len() as u64).to_le_bytes());
    file
}

/// Saves the sound of a plugin as an `.aupreset` file.
pub fn save_au_preset<P: Plugin>(
    plugin: &P,
    params: &ParamStore,
    name: &str,
) -> Result<Vec<u8>, HostPresetError> {
    let AuIds {
        manufacturer,
        subtype,
    } = P::AU.ok_or(HostPresetError::NoAuIds)?;
    let code = |code: [u8; 4]| ("integer", u32::from_be_bytes(code).to_string());
    let name = name.chars().filter(|letter| !letter.is_control()).collect();
    let state = base64(&save_state(params, &plugin.save_extra()));
    let entries = [
        ("data", ("data", state)),
        ("manufacturer", code(manufacturer)),
        ("name", ("string", name)),
        ("subtype", code(subtype)),
        ("type", code(*au_component_type(&P::descriptor()))),
        ("version", ("integer", "0".to_owned())),
    ];
    let element = |name: &str, text: String| {
        let mut element = Element::new(name);
        element.children.push(Node::Text(text));
        Node::Element(element)
    };
    let mut list = Element::new("dict");
    for (key, (kind, value)) in entries {
        list.children.push(element("key", key.to_owned()));
        list.children.push(element(kind, value));
    }
    let mut root = Element::new("plist");
    root.attributes
        .push(("version".to_owned(), "1.0".to_owned()));
    root.children.push(Node::Element(list));
    let text = root.to_text().map_err(|_| HostPresetError::Damaged)?;
    Ok(text.into_bytes())
}

/// Loads a `.vstpreset` or `.aupreset` file, and returns the name if the file has one. The
/// contents decide the format. Nothing changes when the file cannot be read.
pub fn load_host_preset<P: Plugin>(
    plugin: &mut P,
    params: &ParamStore,
    file: &[u8],
) -> Result<Option<String>, HostPresetError> {
    let (state, name) = if file.starts_with(VST3_MAGIC) {
        let class = vst3_class_number(&P::descriptor().id);
        (vst3_state(file, class)?.to_vec(), None)
    } else {
        au_state(file, P::AU.ok_or(HostPresetError::NoAuIds)?)?
    };
    let extra = load_state(params, &state)?;
    plugin.load_extra(extra).map_err(HostPresetError::Plugin)?;
    Ok(name)
}

fn vst3_state(file: &[u8], class: u128) -> Result<&[u8], HostPresetError> {
    let part = |start: usize, length: usize| {
        let end = start.checked_add(length);
        end.and_then(|end| file.get(start..end))
            .ok_or(HostPresetError::Damaged)
    };
    let long = |start: usize| {
        let bytes = part(start, 8)?.try_into().map(u64::from_le_bytes);
        let number = bytes.ok().and_then(|number| usize::try_from(number).ok());
        number.ok_or(HostPresetError::Damaged)
    };
    let found = std::str::from_utf8(part(8, 32)?).ok();
    let found = found.and_then(|text| u128::from_str_radix(text, 16).ok());
    if found.ok_or(HostPresetError::Damaged)? != class {
        return Err(HostPresetError::OtherPlugin);
    }
    let list = long(40)?;
    if part(list, 4)? != VST3_LIST {
        return Err(HostPresetError::Damaged);
    }
    let entries = part(list, file.len().saturating_sub(list))?.get(8..);
    let mut entries = entries.ok_or(HostPresetError::Damaged)?.chunks_exact(20);
    let place = entries.position(|entry| entry.starts_with(VST3_STATE));
    let entry = list + 8 + place.ok_or(HostPresetError::Damaged)? * 20;
    part(long(entry + 4)?, long(entry + 12)?)
}

fn au_state(file: &[u8], ids: AuIds) -> Result<(Vec<u8>, Option<String>), HostPresetError> {
    let text = std::str::from_utf8(file).map_err(|_| HostPresetError::NotPreset)?;
    let root = parse(text, Limits::default()).map_err(|_| HostPresetError::NotPreset)?;
    let list = root.child("dict").ok_or(HostPresetError::NotPreset)?;
    let items: Vec<_> = list.elements().collect();
    let find = |key: &str, kind: &str| {
        let mut pairs = items.chunks_exact(2);
        let found = pairs.find(|pair| pair[0].text() == key && pair[1].name == kind);
        found.map(|pair| pair[1].text())
    };
    let is_ours = [("manufacturer", ids.manufacturer), ("subtype", ids.subtype)]
        .into_iter()
        .map(|(key, code)| {
            let found = find(key, "integer")?.trim().parse::<i64>().ok()?;
            Some(found as u32 == u32::from_be_bytes(code))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(HostPresetError::NotPreset)?;
    if is_ours.contains(&false) {
        return Err(HostPresetError::OtherPlugin);
    }
    let state = find("data", "data").and_then(|text| from_base64(&text));
    Ok((
        state.ok_or(HostPresetError::Damaged)?,
        find("name", "string"),
    ))
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let bits = chunk
            .iter()
            .fold(0, |bits, byte| bits << 8 | u32::from(*byte));
        let bits = bits << (8 * (3 - chunk.len()));
        for digit in 0..4 {
            text.push(if digit <= chunk.len() {
                char::from(DIGITS[(bits >> (18 - 6 * digit)) as usize & 63])
            } else {
                '='
            });
        }
    }
    text
}

fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0_u32, 0);
    let letters = text.bytes().filter(|letter| !letter.is_ascii_whitespace());
    for letter in letters.take_while(|letter| *letter != b'=') {
        let digit = DIGITS.iter().position(|digit| *digit == letter)?;
        bits = bits << 6 | digit as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count) as u8);
        }
    }
    Some(bytes)
}
