use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use wry::http::Uri;

type Sources = Vec<(String, Read)>;
type Read = Box<dyn FnMut(&mut Vec<f32>) + Send>;

pub(crate) const PATH: &str = "/telemetry";

/// Live numbers for meters and scopes. A page reads them as one binary block per frame.
#[derive(Clone, Default)]
pub(crate) struct Telemetry(Arc<Mutex<Sources>>);

impl Telemetry {
    fn sources(&self) -> MutexGuard<'_, Sources> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn add(&self, name: &str, read: Read) {
        self.sources().push((name.to_owned(), read));
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.sources()
            .iter()
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Writes each source listed in the query as a length and that many numbers, all in little
    /// endian order.
    pub(crate) fn respond(&self, uri: &Uri) -> Vec<u8> {
        let mut sources = self.sources();
        let mut bytes = Vec::new();
        let mut values = Vec::new();
        for index in uri.query().unwrap_or_default().split(',') {
            values.clear();
            let source = index
                .parse()
                .ok()
                .and_then(|index: usize| sources.get_mut(index));
            if let Some((_, read)) = source {
                read(&mut values);
            }
            bytes.extend_from_slice(&(values.len() as u32).to_le_bytes());
            bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        }
        bytes
    }
}
