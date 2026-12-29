//! Reads and writes PNG, JPEG and GIF files.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{ColorType, DynamicImage, ExtendedColorType, ImageDecoder, ImageReader};
use vello_common::peniko::ImageAlphaType;

use crate::{GraphicsError, Image};

/// The largest picture that [`Image::decode_with`] accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeLimits {
    /// The longest side in pixels.
    pub side: u32,
    /// The memory for one picture in bytes.
    pub memory: u64,
}

impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            side: 16_384,
            memory: 256 * 1024 * 1024,
        }
    }
}

/// How [`Image::encode`] stores a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageFormat {
    /// Keeps every pixel.
    Png,
    /// Small files for photos, with a quality from 1 to 100. Transparent parts turn white.
    Jpeg { quality: u8 },
    /// At most 256 colors, and pixels are either opaque or transparent.
    Gif,
}

fn decode_error(error: image::ImageError) -> GraphicsError {
    match error {
        image::ImageError::Limits(_) => GraphicsError::ImageLimit,
        other => GraphicsError::Decode(other.to_string()),
    }
}

fn encode_error(error: image::ImageError) -> GraphicsError {
    GraphicsError::Encode(error.to_string())
}

impl Image {
    /// Reads a PNG, JPEG or GIF file. The contents decide the format. An animated GIF gives its
    /// first picture, and a photo is turned the way its camera was held.
    pub fn decode(file: &[u8]) -> Result<Self, GraphicsError> {
        Self::decode_with(file, DecodeLimits::default())
    }

    /// Like [`Image::decode`], with other limits.
    pub fn decode_with(file: &[u8], limits: DecodeLimits) -> Result<Self, GraphicsError> {
        let mut reader = ImageReader::new(Cursor::new(file))
            .with_guessed_format()
            .map_err(|error| GraphicsError::Decode(error.to_string()))?;
        let mut allowed = image::Limits::default();
        allowed.max_image_width = Some(limits.side);
        allowed.max_image_height = Some(limits.side);
        allowed.max_alloc = Some(limits.memory);
        reader.limits(allowed);
        let mut decoder = reader.into_decoder().map_err(decode_error)?;
        let (width, height) = decoder.dimensions();
        let pixels = u64::from(width) * u64::from(height);
        if width.max(height) > limits.side || pixels.saturating_mul(4) > limits.memory {
            return Err(GraphicsError::ImageLimit);
        }
        let orientation = decoder.orientation().map_err(decode_error)?;
        let mut picture = DynamicImage::from_decoder(decoder).map_err(decode_error)?;
        picture.apply_orientation(orientation);
        let picture = picture.into_rgba8();
        let (width, height) = picture.dimensions();
        Self::from_rgba(width, height, picture.into_raw())
    }

    /// The red, green, blue and alpha bytes, row by row. The colors are not multiplied by alpha.
    pub fn to_rgba(&self) -> Vec<u8> {
        let pixels = self.pixels.as_ref().clone();
        pixels.take_rgba8(ImageAlphaType::Alpha)
    }

    /// Writes the picture as a file.
    pub fn encode(&self, format: ImageFormat) -> Result<Vec<u8>, GraphicsError> {
        let mut file = Cursor::new(Vec::new());
        let (width, height) = (self.width(), self.height());
        let format = match format {
            ImageFormat::Jpeg { quality } => {
                let pixels = self.pixels.data_as_u8_slice();
                let on_white = |pixel: &[u8; 4]| {
                    let white = 255 - pixel[3];
                    [0, 1, 2].map(|channel| pixel[channel].saturating_add(white))
                };
                let colors: Vec<u8> = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(on_white)
                    .collect();
                JpegEncoder::new_with_quality(&mut file, quality.clamp(1, 100))
                    .encode(&colors, width, height, ExtendedColorType::Rgb8)
                    .map_err(encode_error)?;
                return Ok(file.into_inner());
            }
            ImageFormat::Png => image::ImageFormat::Png,
            ImageFormat::Gif => image::ImageFormat::Gif,
        };
        let pixels = self.to_rgba();
        image::write_buffer_with_format(
            &mut file,
            &pixels,
            width,
            height,
            ColorType::Rgba8,
            format,
        )
        .map_err(encode_error)?;
        Ok(file.into_inner())
    }
}
