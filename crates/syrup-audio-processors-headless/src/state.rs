use crate::ParamStore;

const MAGIC: &[u8; 4] = b"SYRP";
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StateError {
    #[error("this is not SYRUP plugin state")]
    NotState,
    #[error("state version {0} was written by a newer release")]
    NewerVersion(u32),
    #[error("the state is damaged or cut short")]
    Damaged,
}

/// Writes every parameter by id, followed by the plugin's own data.
pub fn save_state(params: &ParamStore, extra: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(16 + params.len() * 32 + extra.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&VERSION.to_le_bytes());
    bytes.extend_from_slice(&(params.len() as u32).to_le_bytes());
    for index in 0..params.len() {
        let id = params.spec(index).id.as_bytes();
        bytes.extend_from_slice(&(id.len() as u32).to_le_bytes());
        bytes.extend_from_slice(id);
        bytes.extend_from_slice(&params.get(index).to_le_bytes());
    }
    bytes.extend_from_slice(&(extra.len() as u64).to_le_bytes());
    bytes.extend_from_slice(extra);
    bytes
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], StateError> {
        if length > self.0.len() {
            return Err(StateError::Damaged);
        }
        let (taken, rest) = self.0.split_at(length);
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], StateError> {
        self.take(N)?.try_into().map_err(|_| StateError::Damaged)
    }
}

/// Restores parameters and returns the plugin's own data.
///
/// Parameters missing from the state return to their defaults and unknown ones are ignored.
/// Nothing changes when the state cannot be read.
pub fn load_state<'a>(params: &ParamStore, bytes: &'a [u8]) -> Result<&'a [u8], StateError> {
    let mut reader = Reader(bytes);
    if reader.take(4).map_err(|_| StateError::NotState)? != MAGIC {
        return Err(StateError::NotState);
    }
    let version = u32::from_le_bytes(reader.array()?);
    if version > VERSION {
        return Err(StateError::NewerVersion(version));
    }
    let mut values: Vec<f64> = (0..params.len())
        .map(|index| params.spec(index).default)
        .collect();
    for _ in 0..u32::from_le_bytes(reader.array()?) {
        let length = u32::from_le_bytes(reader.array()?);
        let id = reader.take(length as usize)?;
        let value = f64::from_le_bytes(reader.array()?);
        let index = std::str::from_utf8(id)
            .ok()
            .and_then(|id| params.index_of(id));
        if let Some(index) = index {
            values[index] = value;
        }
    }
    let length =
        usize::try_from(u64::from_le_bytes(reader.array()?)).map_err(|_| StateError::Damaged)?;
    let extra = reader.take(length)?;
    for (index, value) in values.into_iter().enumerate() {
        params.set(index, value);
    }
    Ok(extra)
}
