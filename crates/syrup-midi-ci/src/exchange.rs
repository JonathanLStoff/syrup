use std::time::Instant;

use crate::message::{PropertyChunk, PropertyKind, Response};
use crate::{Encoding, Muid, Property};

/// The bytes of a property message without its header and body.
const FRAME: usize = 24;
const LARGEST_BODY: usize = 0x3FFF;

/// Names a question to another device, so that its answer can be told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(pub(crate) u64);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    #[error("the device did not answer in time")]
    TimedOut,
    #[error("the device refused with the code {:#04X} {}", .0.status, .0.text)]
    Refused(Response),
    #[error("the device is gone")]
    Lost,
    #[error("the answer is damaged or too long")]
    Unreadable,
}

/// Cuts a property into messages of up to `max_sysex` bytes.
pub(crate) fn chunks(request: u8, property: &Property, max_sysex: u32) -> Vec<PropertyChunk> {
    let (header, body) = property.to_wire();
    let room = (max_sysex as usize).saturating_sub(FRAME).max(64);
    let first = room.saturating_sub(header.len()).min(body.len());
    let (start, rest) = body.split_at(first.min(LARGEST_BODY));
    let parts = rest.chunks(room.min(LARGEST_BODY));
    let count = parts.len() as u16 + 1;
    let mut header = Some(header);
    std::iter::once(start)
        .chain(parts)
        .zip(1..)
        .map(|(body, number)| PropertyChunk {
            request,
            header: header.take().unwrap_or_default(),
            count,
            number,
            body: body.to_vec(),
        })
        .collect()
}

/// A property that arrives in parts.
pub(crate) struct Incoming {
    pub(crate) peer: Muid,
    pub(crate) kind: PropertyKind,
    pub(crate) request: u8,
    pub(crate) deadline: Instant,
    property: Property,
    next: u16,
}

pub(crate) enum Step {
    More,
    Finished(Property),
    OutOfOrder,
    TooLarge,
    BadHeader,
    BadEncoding,
}

impl Incoming {
    pub(crate) fn new(
        peer: Muid,
        kind: PropertyKind,
        chunk: &PropertyChunk,
        deadline: Instant,
    ) -> Option<Self> {
        Some(Self {
            peer,
            kind,
            request: chunk.request,
            deadline,
            property: Property::read_header(&chunk.header)?,
            next: 1,
        })
    }

    /// Adds a part. `usual` is the encoding of an answer that does not name one.
    pub(crate) fn add(&mut self, chunk: &PropertyChunk, usual: Encoding, limit: usize) -> Step {
        if chunk.number != self.next || chunk.count != 0 && chunk.number > chunk.count {
            return Step::OutOfOrder;
        }
        if self.property.body.len() + chunk.body.len() > limit {
            return Step::TooLarge;
        }
        self.next += 1;
        self.property.body.extend_from_slice(&chunk.body);
        if chunk.number != chunk.count {
            return Step::More;
        }
        let encoding = if self.property.has_encoding() {
            self.property.encoding()
        } else {
            Some(usual)
        };
        let Some(encoding) = encoding else {
            return Step::BadEncoding;
        };
        let mut property = std::mem::take(&mut self.property);
        match encoding.decode(&property.body, limit) {
            Some(body) => {
                property.body = body;
                Step::Finished(property)
            }
            None => Step::TooLarge,
        }
    }
}
