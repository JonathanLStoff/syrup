use std::io::Read;

use flate2::Compression;
use flate2::read::{ZlibDecoder, ZlibEncoder};
use syrup_core::json::{self, Limits, Map, Value};

const ENCODING: &str = "mutualEncoding";
const STATUS: &str = "status";
const HEADER_LIMITS: Limits = Limits {
    bytes: 1 << 14,
    depth: 8,
};

/// How a body travels in bytes of 7 bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoding {
    #[default]
    Ascii,
    /// Seven bytes as eight.
    Mcoded7,
    /// Compressed first.
    Zlib,
}

impl Encoding {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ascii => "ASCII",
            Self::Mcoded7 => "Mcoded7",
            Self::Zlib => "zlib+Mcoded7",
        }
    }

    pub(crate) fn encode(self, body: &[u8]) -> Vec<u8> {
        match self {
            Self::Ascii => body.to_vec(),
            Self::Mcoded7 => to_mcoded7(body),
            Self::Zlib => {
                let mut packed = Vec::new();
                // Reading from memory cannot fail.
                let _ = ZlibEncoder::new(body, Compression::default()).read_to_end(&mut packed);
                to_mcoded7(&packed)
            }
        }
    }

    /// Returns `None` for damaged data and for more than `limit` bytes.
    pub(crate) fn decode(self, body: &[u8], limit: usize) -> Option<Vec<u8>> {
        let bytes = match self {
            _ if body.is_empty() => Vec::new(),
            Self::Ascii => body.to_vec(),
            Self::Mcoded7 => from_mcoded7(body),
            Self::Zlib => {
                let packed = from_mcoded7(body);
                let mut bytes = Vec::new();
                let mut reader = ZlibDecoder::new(&*packed).take(limit as u64 + 1);
                reader.read_to_end(&mut bytes).ok()?;
                bytes
            }
        };
        (bytes.len() <= limit).then_some(bytes)
    }
}

/// Each group of up to seven bytes follows a byte with their highest bits.
fn to_mcoded7(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + bytes.len().div_ceil(7));
    for group in bytes.chunks(7) {
        let bits = group.iter().enumerate();
        out.push(bits.fold(0, |bits, (index, byte)| bits | (byte >> 7) << (6 - index)));
        out.extend(group.iter().map(|byte| byte & 0x7F));
    }
    out
}

fn from_mcoded7(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for group in bytes.chunks(8) {
        let rest = group[1..].iter().enumerate();
        out.extend(rest.map(|(index, byte)| byte | (group[0] >> (6 - index) & 1) << 7));
    }
    out
}

/// Writes other characters than ASCII as `\u` and four digits, as JSON does.
pub(crate) fn ascii(text: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii() {
            out.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                // Writing to a string cannot fail.
                let _ = write!(out, "\\u{unit:04x}");
            }
        }
    }
    out
}

/// Reads text from [`ascii`].
pub(crate) fn unescaped(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut units = Vec::with_capacity(text.len());
    let mut rest = &*text;
    while let Some(character) = rest.chars().next() {
        let digits = rest.strip_prefix("\\u").and_then(|rest| rest.get(..4));
        let unit = digits.and_then(|digits| u16::from_str_radix(digits, 16).ok());
        match unit {
            Some(unit) => {
                units.push(unit);
                rest = &rest[6..];
            }
            None => {
                units.extend_from_slice(character.encode_utf16(&mut [0; 2]));
                rest = &rest[character.len_utf8()..];
            }
        }
    }
    String::from_utf16_lossy(&units)
}

/// A question about a property or its answer: a header of names and values, and a body, which is
/// JSON for all but a few resources.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Property {
    pub header: Map<String, Value>,
    pub body: Vec<u8>,
}

impl Property {
    /// Names a resource, such as `DeviceInfo` or `ChannelList`.
    pub fn of(resource: &str) -> Self {
        Self::default().with("resource", resource)
    }

    /// An answer. 200 stands for success, and the numbers mean the same as in HTTP.
    pub fn answer(status: u16) -> Self {
        Self::default().with(STATUS, status)
    }

    /// Adds a value to the header, such as `resId`, `offset` or `limit`.
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.header.insert(name.to_owned(), value.into());
        self
    }

    pub fn with_json(mut self, body: &Value) -> Self {
        self.body = ascii(&body.to_string()).into_bytes();
        self
    }

    /// Asks for the body in this encoding, or sends it this way.
    pub fn encoded(self, encoding: Encoding) -> Self {
        self.with(ENCODING, encoding.name())
    }

    /// A text of the header.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.header.get(name)?.as_str()
    }

    pub fn resource(&self) -> &str {
        self.text("resource").unwrap_or_default()
    }

    pub fn status(&self) -> Option<u16> {
        self.header.get(STATUS)?.as_u64()?.try_into().ok()
    }

    pub fn is_success(&self) -> bool {
        self.status().is_some_and(|status| status / 100 == 2)
    }

    pub fn json(&self) -> Result<Value, json::JsonError> {
        json::parse(&self.body, Limits::default())
    }

    /// `None` when the header names an encoding that nobody knows.
    pub(crate) fn encoding(&self) -> Option<Encoding> {
        let Some(name) = self.header.get(ENCODING) else {
            return Some(Encoding::Ascii);
        };
        [Encoding::Ascii, Encoding::Mcoded7, Encoding::Zlib]
            .into_iter()
            .find(|encoding| name.as_str() == Some(encoding.name()))
    }

    pub(crate) fn has_encoding(&self) -> bool {
        self.header.contains_key(ENCODING)
    }

    /// The bytes of the header and the body. A body with 8 bits never travels as ASCII.
    pub(crate) fn to_wire(&self) -> (Vec<u8>, Vec<u8>) {
        let mut encoding = self.encoding().unwrap_or_default();
        let mut header = self.header.clone();
        if encoding == Encoding::Ascii && !self.body.is_ascii() {
            encoding = Encoding::Mcoded7;
            header.insert(ENCODING.to_owned(), encoding.name().into());
        }
        let header = ascii(&Value::Object(header).to_string()).into_bytes();
        (header, encoding.encode(&self.body))
    }

    pub(crate) fn read_header(bytes: &[u8]) -> Option<Self> {
        match json::parse(bytes, HEADER_LIMITS).ok()? {
            Value::Object(header) => Some(Self {
                header,
                body: Vec::new(),
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_bits_travel_in_seven() {
        assert_eq!(to_mcoded7(&[0x81, 0x02, 0x83]), [0x50, 1, 2, 3]);
        for length in 0..40_u8 {
            let bytes: Vec<u8> = (0..length).map(|byte| byte.wrapping_mul(37)).collect();
            for encoding in [Encoding::Mcoded7, Encoding::Zlib] {
                let sent = encoding.encode(&bytes);
                assert!(sent.is_ascii());
                assert_eq!(encoding.decode(&sent, 64), Some(bytes.clone()));
            }
        }
    }

    #[test]
    fn a_small_message_cannot_unpack_to_a_huge_one() {
        let sent = Encoding::Zlib.encode(&vec![0; 1 << 20]);
        assert!(sent.len() < 4096);
        assert_eq!(Encoding::Zlib.decode(&sent, 1 << 16), None);
    }

    #[test]
    fn text_survives() {
        for text in ["", "a", "Größe 🎹", "\\u", "\\u12", "é\\"] {
            assert_eq!(unescaped(ascii(text).as_bytes()), text);
        }
    }
}
