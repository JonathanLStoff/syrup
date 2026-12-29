use std::io;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rosc::{OscPacket, OscTime};

/// The largest packet accepted, which is also the most that UDP can carry.
pub const MAX_PACKET: usize = 65_507;
/// How deeply bundles and arrays may contain each other.
pub const MAX_DEPTH: usize = 16;
/// Seconds from 1900, where OSC time starts, to 1970.
const EPOCH_OFFSET: u64 = 2_208_988_800;

#[derive(Debug, thiserror::Error)]
pub enum OscError {
    #[error(transparent)]
    Network(#[from] io::Error),
    #[error("this is not a valid OSC packet")]
    Invalid,
    #[error("an OSC packet can hold {MAX_PACKET} bytes, not {0}")]
    TooLarge(usize),
    #[error("an OSC address starts with a slash")]
    Address,
}

/// Refuses packets that nest so deeply that decoding them would exhaust the stack.
fn is_flat_enough(bytes: &[u8], depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    let Some(mut elements) = bytes.strip_prefix(b"#bundle\0") else {
        let mut texts = bytes
            .split(|byte| *byte == 0)
            .filter(|text| !text.is_empty());
        let tags = texts.nth(1).unwrap_or_default();
        let mut open = 0usize;
        return tags.iter().all(|tag| {
            match tag {
                b'[' => open += 1,
                b']' => open = open.saturating_sub(1),
                _ => {}
            }
            open <= MAX_DEPTH
        });
    };
    elements = elements.get(8..).unwrap_or_default();
    while let Some((length, rest)) = elements.split_first_chunk::<4>() {
        let length = u32::from_be_bytes(*length) as usize;
        let Some(element) = rest.get(..length) else {
            return false;
        };
        if !is_flat_enough(element, depth + 1) {
            return false;
        }
        elements = &rest[length..];
    }
    elements.is_empty()
}

pub fn decode(bytes: &[u8]) -> Result<OscPacket, OscError> {
    if bytes.len() > MAX_PACKET {
        return Err(OscError::TooLarge(bytes.len()));
    }
    if bytes.len() % 4 != 0 || !is_flat_enough(bytes, 0) {
        return Err(OscError::Invalid);
    }
    match rosc::decoder::decode_udp(bytes) {
        Ok(([], packet)) => Ok(packet),
        _ => Err(OscError::Invalid),
    }
}

pub fn encode(packet: &OscPacket) -> Result<Vec<u8>, OscError> {
    if !has_addresses(packet) {
        return Err(OscError::Address);
    }
    let bytes = rosc::encoder::encode(packet).map_err(|_| OscError::Invalid)?;
    if bytes.len() > MAX_PACKET {
        return Err(OscError::TooLarge(bytes.len()));
    }
    Ok(bytes)
}

fn has_addresses(packet: &OscPacket) -> bool {
    match packet {
        OscPacket::Message(message) => message.addr.starts_with('/'),
        OscPacket::Bundle(bundle) => bundle.content.iter().all(has_addresses),
    }
}

/// When a bundle should take effect, or `None` for immediately.
pub fn time_from(time: OscTime) -> Option<SystemTime> {
    let seconds = u64::from(time.seconds).checked_sub(EPOCH_OFFSET)?;
    let nanoseconds = (u64::from(time.fractional) * 1_000_000_000) >> 32;
    Some(UNIX_EPOCH + Duration::new(seconds, nanoseconds as u32))
}

/// The time to put in a bundle. Moments that OSC cannot express become immediately.
pub fn time_to(time: SystemTime) -> OscTime {
    const IMMEDIATELY: OscTime = OscTime {
        seconds: 0,
        fractional: 1,
    };
    let Ok(since) = time.duration_since(UNIX_EPOCH) else {
        return IMMEDIATELY;
    };
    u32::try_from(since.as_secs() + EPOCH_OFFSET).map_or(IMMEDIATELY, |seconds| OscTime {
        seconds,
        fractional: ((u64::from(since.subsec_nanos()) << 32) / 1_000_000_000) as u32,
    })
}
