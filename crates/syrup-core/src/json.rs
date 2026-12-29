pub use serde_json::{Map, Number, Value, json};

/// The most a parser will accept from a file nobody has checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub bytes: usize,
    /// How deeply values may nest. JSON never allows more than 127.
    pub depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 64 << 20,
            depth: 64,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum JsonError {
    #[error("the text is {0} bytes, over the limit")]
    TooLarge(usize),
    #[error("the values are nested more than {0} levels deep")]
    TooDeep(usize),
    #[error(transparent)]
    Invalid(#[from] serde_json::Error),
}

pub fn parse(text: &[u8], limits: Limits) -> Result<Value, JsonError> {
    if text.len() > limits.bytes {
        return Err(JsonError::TooLarge(text.len()));
    }
    let (mut depth, mut in_text, mut escaped) = (0usize, false, false);
    for byte in text {
        match byte {
            _ if escaped => escaped = false,
            b'\\' if in_text => escaped = true,
            b'"' => in_text = !in_text,
            _ if in_text => {}
            b'[' | b'{' => {
                depth += 1;
                if depth > limits.depth {
                    return Err(JsonError::TooDeep(limits.depth));
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(serde_json::from_slice(text)?)
}

/// Writes JSON with line breaks and indentation.
pub fn to_text(value: &Value) -> String {
    format!("{value:#}")
}
