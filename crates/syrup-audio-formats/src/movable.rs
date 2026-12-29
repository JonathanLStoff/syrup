#![allow(unsafe_code)]

use std::ops::{Deref, DerefMut};

#[cfg(feature = "opus")]
use opusic_c::multistream::{Decoder, Encoder};
#[cfg(feature = "vorbis")]
use vorbis_rs::VorbisEncoder;

#[cfg(feature = "vorbis")]
use crate::Target;

/// A codec that may move to another thread.
pub(crate) struct Movable<T>(T);

#[cfg(feature = "opus")]
impl Movable<Decoder> {
    pub(crate) fn decoder(codec: Decoder) -> Self {
        Self(codec)
    }
}

#[cfg(feature = "opus")]
impl Movable<Encoder> {
    pub(crate) fn encoder(codec: Encoder) -> Self {
        Self(codec)
    }
}

#[cfg(feature = "vorbis")]
impl Movable<VorbisEncoder<Box<dyn Target>>> {
    pub(crate) fn vorbis(codec: VorbisEncoder<Box<dyn Target>>) -> Self {
        Self(codec)
    }

    pub(crate) fn into_inner(self) -> VorbisEncoder<Box<dyn Target>> {
        self.0
    }
}

// SAFETY: only the constructors above make this type. libopus and libvorbis keep the whole state of
// a codec in memory that the value owns alone, and they use no thread-local or shared state.
// `Target` is `Send`.
unsafe impl<T> Send for Movable<T> {}

impl<T> Deref for Movable<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for Movable<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}
