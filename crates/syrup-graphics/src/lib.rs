//! Draws native interfaces.
//!
//! Everything draws through [`GraphicsContext`]. A window shows it with the graphics card when
//! there is one and with the processor when there is none, and both look the same up to small
//! differences at smooth edges.

mod context;
#[cfg(feature = "gpu")]
mod gpu;
#[cfg(feature = "gpu")]
mod shader;
mod software;
mod text;
#[cfg(feature = "window")]
mod window;

pub use context::{Brush, GraphicsContext, Image};
#[cfg(feature = "gpu")]
pub use gpu::Gpu;
#[cfg(feature = "gpu")]
pub use shader::{GpuTexture, Shader};
pub use software::SoftwareRenderer;
pub use text::{Caret, Fonts, Slant, Step, Text, TextAlign, TextStyle};
pub use vello_common::kurbo as geometry;
pub use vello_common::peniko::{BlendMode, Color, Compose, Extend, Fill, Gradient, Mix};
#[cfg(feature = "gpu")]
pub use wgpu;
#[cfg(feature = "window")]
pub use window::WindowRenderer;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GraphicsError {
    #[error("an image is empty, too large, or has the wrong number of bytes")]
    Image,
    #[error("this is not a font file")]
    Font,
    #[error("no graphics card can draw this: {0}")]
    Gpu(String),
    #[error("the shader has a mistake: {0}")]
    Shader(String),
    #[error("the window cannot show pictures: {0}")]
    Window(String),
}
