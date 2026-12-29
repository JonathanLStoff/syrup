use std::sync::Arc;
#[cfg(feature = "gpu")]
use std::sync::atomic::{AtomicU64, Ordering};

use vello_common::kurbo::{Affine, BezPath, Diagonal2, Point, Rect, Size, Stroke};
use vello_common::peniko::{self, BlendMode, Color, Fill, Gradient, ImageAlphaType};
use vello_common::pixmap::{PixelMetadata, Pixmap};

#[cfg(feature = "gpu")]
use crate::{Gpu, GpuTexture};
use crate::{GraphicsError, Text};

/// Images and textures share their numbers.
#[cfg(feature = "gpu")]
pub(crate) fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Draws in points, from the top left.
pub trait GraphicsContext {
    /// The size of everything there is to draw on.
    fn size(&self) -> Size;

    /// How many pixels one point has, before any [`GraphicsContext::transform`].
    fn scale(&self) -> f64;

    /// Remembers the transform, the clips and the layers for [`GraphicsContext::restore`].
    fn save(&mut self);

    /// Goes back to the last [`GraphicsContext::save`] and ends what began after it.
    fn restore(&mut self);

    /// Moves, scales or turns what is drawn from here on.
    fn transform(&mut self, transform: Affine);

    /// Draws only inside of a shape from here on.
    fn clip(&mut self, path: &BezPath);
    fn clip_rect(&mut self, rect: Rect);

    /// Draws into a layer of its own, which is mixed in as one picture when it ends.
    fn layer(&mut self, opacity: f32, blend: BlendMode);

    fn fill(&mut self, path: &BezPath, rule: Fill, brush: &Brush);
    fn fill_rect(&mut self, rect: Rect, brush: &Brush);
    fn stroke(&mut self, path: &BezPath, stroke: &Stroke, brush: &Brush);

    /// Draws a soft shadow of a rectangle with round corners. `blur` is the standard deviation.
    fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: Color);

    /// Stretches an image over a rectangle.
    fn image(&mut self, image: &Image, to: Rect, opacity: f32);

    /// Draws text with its top left corner at a point.
    fn text(&mut self, text: &Text, at: Point, brush: &Brush);

    /// The graphics card, for passes of your own. `None` if the processor draws.
    ///
    /// Submit the passes at once and draw their result with [`GraphicsContext::texture`]. Most
    /// effects are easier with a [`Shader`](crate::Shader).
    #[cfg(feature = "gpu")]
    fn gpu(&self) -> Option<Arc<Gpu>>;

    /// Stretches a picture on the graphics card over a rectangle. Nothing happens if another card
    /// or the processor draws.
    #[cfg(feature = "gpu")]
    fn texture(&mut self, texture: &GpuTexture, to: Rect, opacity: f32);
}

/// What a shape is filled with.
#[derive(Clone, Debug)]
pub enum Brush {
    Color(Color),
    Gradient(Gradient),
}

impl From<Color> for Brush {
    fn from(color: Color) -> Self {
        Self::Color(color)
    }
}

impl From<Gradient> for Brush {
    fn from(gradient: Gradient) -> Self {
        Self::Gradient(gradient)
    }
}

/// A picture in memory. Copies share the same pixels.
#[derive(Clone, Debug)]
pub struct Image {
    #[cfg(feature = "gpu")]
    pub(crate) id: u64,
    pub(crate) pixels: Arc<Pixmap>,
}

impl Image {
    /// Makes an image from red, green, blue and alpha bytes, row by row. The colors are not
    /// multiplied by alpha.
    pub fn from_rgba(width: u32, height: u32, bytes: Vec<u8>) -> Result<Self, GraphicsError> {
        Self::from_pixels(width, height, bytes, ImageAlphaType::Alpha)
    }

    pub(crate) fn from_pixels(
        width: u32,
        height: u32,
        bytes: Vec<u8>,
        alpha: ImageAlphaType,
    ) -> Result<Self, GraphicsError> {
        let side = |length: u32| u16::try_from(length).ok().filter(|length| *length > 0);
        let (width, height) = side(width).zip(side(height)).ok_or(GraphicsError::Image)?;
        if bytes.len() != usize::from(width) * usize::from(height) * 4 {
            return Err(GraphicsError::Image);
        }
        let bytes = bytes.into_boxed_slice().into_vec();
        let alpha = PixelMetadata::new(alpha, true);
        let pixels = Pixmap::from_parts(bytes, width, height, alpha);
        Ok(Self {
            #[cfg(feature = "gpu")]
            id: next_id(),
            pixels: Arc::new(pixels),
        })
    }

    pub fn width(&self) -> u32 {
        self.pixels.width().into()
    }

    pub fn height(&self) -> u32 {
        self.pixels.height().into()
    }
}

pub(crate) type Paint = vello_common::paint::PaintType;

/// What the two scene types have in common. They only share their names, not a trait.
pub(crate) trait Scene {
    fn set_transform(&mut self, transform: Affine);
    fn set_paint(&mut self, paint: Paint, transform: Affine);
    fn fill_path(&mut self, path: &BezPath, rule: Fill);
    fn fill_rect(&mut self, rect: &Rect);
    fn stroke_path(&mut self, path: &BezPath, stroke: &Stroke);
    fn shadow(&mut self, rect: &Rect, radius: f32, blur: f32);
    fn clip_path(&mut self, path: &BezPath);
    fn clip_rect(&mut self, rect: &Rect);
    fn pop_clip(&mut self);
    fn push_layer(&mut self, blend: BlendMode, opacity: f32);
    fn pop_layer(&mut self);
    fn fill_glyphs(&mut self, run: &parley::GlyphRun<'_, ()>);
    /// The image as a paint of this renderer.
    fn image_source(&mut self, image: &Image) -> vello_common::paint::ImageSource;
    #[cfg(feature = "gpu")]
    fn gpu(&self) -> Option<Arc<Gpu>>;
    /// The texture as a paint. `None` if this renderer cannot reach it.
    #[cfg(feature = "gpu")]
    fn texture_source(&mut self, texture: &GpuTexture) -> Option<vello_common::paint::ImageSource>;
}

macro_rules! scene_methods {
    () => {
        fn set_transform(&mut self, transform: Affine) {
            self.scene.set_transform(transform);
        }

        fn set_paint(&mut self, paint: Paint, transform: Affine) {
            self.scene.set_paint(paint);
            self.scene.set_paint_transform(transform);
        }

        fn fill_path(&mut self, path: &BezPath, rule: Fill) {
            self.scene.set_fill_rule(rule);
            self.scene.fill_path(path);
        }

        fn fill_rect(&mut self, rect: &Rect) {
            self.scene.fill_rect(rect);
        }

        fn stroke_path(&mut self, path: &BezPath, stroke: &Stroke) {
            self.scene.set_stroke(stroke.clone());
            self.scene.stroke_path(path);
        }

        fn shadow(&mut self, rect: &Rect, radius: f32, blur: f32) {
            self.scene.fill_blurred_rounded_rect(rect, radius, blur);
        }

        fn clip_path(&mut self, path: &BezPath) {
            self.scene.set_fill_rule(Fill::NonZero);
            self.scene.push_clip_path(path);
        }

        fn clip_rect(&mut self, rect: &Rect) {
            self.scene.push_clip_rect(rect);
        }

        fn pop_clip(&mut self) {
            self.scene.pop_clip();
        }

        fn push_layer(&mut self, blend: BlendMode, opacity: f32) {
            self.scene
                .push_layer(None, Some(blend), Some(opacity), None, None);
        }

        fn pop_layer(&mut self) {
            self.scene.pop_layer();
        }

        fn fill_glyphs(&mut self, line: &parley::GlyphRun<'_, ()>) {
            let run = line.run();
            let synthesis = run.synthesis();
            let axes = run.normalized_coords().iter();
            let axes: Vec<i16> = axes.map(|axis| axis.to_bits()).collect();
            let mut glyphs = self
                .scene
                .glyph_run(self.resources, run.font())
                .font_size(run.font_size())
                .normalized_coords(&axes);
            if synthesis.embolden() {
                let bolder = crate::context::synthetic_weight(run.font_size());
                glyphs = glyphs.font_embolden(glifo::FontEmbolden::new(bolder));
            }
            if let Some(degrees) = synthesis.skew() {
                let skew = f64::from(degrees).to_radians().tan();
                glyphs = glyphs.glyph_transform(Affine::skew(-skew, 0.0));
            }
            let positions = line.positioned_glyphs().map(|glyph| glifo::Glyph {
                id: glyph.id,
                x: glyph.x,
                y: glyph.y,
            });
            if let Err(error) = glyphs.fill_glyphs(positions) {
                tracing::debug!("some letters cannot be drawn: {error}");
            }
        }
    };
}
pub(crate) use scene_methods;

/// How much an imitated bold font grows on each side.
pub(crate) fn synthetic_weight(size: f32) -> Diagonal2 {
    let amount = f64::from(size) / 56.0;
    Diagonal2 {
        xx: amount,
        yy: amount,
    }
}

#[derive(Clone, Copy)]
enum Open {
    Clip,
    Layer,
}

/// Draws into a scene of either renderer.
pub(crate) struct Canvas<S: Scene> {
    pub(crate) scene: S,
    size: Size,
    scale: f64,
    transform: Affine,
    open: Vec<Open>,
    saved: Vec<(Affine, usize)>,
}

impl<S: Scene> Canvas<S> {
    /// `origin` turns points into pixels of the scene.
    pub(crate) fn new(scene: S, size: Size, scale: f64, origin: Affine) -> Self {
        let mut canvas = Self {
            scene,
            size,
            scale,
            transform: origin,
            open: Vec::new(),
            saved: Vec::new(),
        };
        canvas.scene.set_transform(origin);
        canvas
    }

    pub(crate) fn finish(mut self) -> S {
        self.close(0);
        self.scene
    }

    fn close(&mut self, count: usize) {
        while self.open.len() > count {
            match self.open.pop() {
                Some(Open::Clip) => self.scene.pop_clip(),
                Some(Open::Layer) => self.scene.pop_layer(),
                None => {}
            }
        }
    }

    fn set_brush(&mut self, brush: &Brush) {
        let paint = match brush {
            Brush::Color(color) => Paint::Solid(*color),
            Brush::Gradient(gradient) => Paint::Gradient(gradient.clone()),
        };
        self.scene.set_paint(paint, Affine::IDENTITY);
    }

    fn picture(
        &mut self,
        image: vello_common::paint::ImageSource,
        (width, height): (u32, u32),
        to: Rect,
        opacity: f32,
    ) {
        let sampler = peniko::ImageSampler::default().with_alpha(opacity.clamp(0.0, 1.0));
        let paint = Paint::Image(peniko::ImageBrush { image, sampler });
        let scale = Affine::scale_non_uniform(
            to.width() / f64::from(width),
            to.height() / f64::from(height),
        );
        let place = Affine::translate(to.origin().to_vec2()) * scale;
        self.scene.set_paint(paint, place);
        self.scene.fill_rect(&to);
    }
}

/// Moves a line of upright text to whole pixels, which keeps it sharp.
fn snap(transform: Affine, point: Point) -> Point {
    let [_, skew_y, skew_x, scale_y, _, _] = transform.as_coeffs();
    if skew_x != 0.0 || skew_y != 0.0 || scale_y == 0.0 {
        return point;
    }
    let y = (transform * point).y;
    Point::new(point.x, point.y + (y.round() - y) / scale_y)
}

impl<S: Scene> GraphicsContext for Canvas<S> {
    fn size(&self) -> Size {
        self.size
    }

    fn scale(&self) -> f64 {
        self.scale
    }

    fn save(&mut self) {
        self.saved.push((self.transform, self.open.len()));
    }

    fn restore(&mut self) {
        if let Some((transform, count)) = self.saved.pop() {
            self.close(count);
            self.transform = transform;
            self.scene.set_transform(transform);
        }
    }

    fn transform(&mut self, transform: Affine) {
        self.transform *= transform;
        self.scene.set_transform(self.transform);
    }

    fn clip(&mut self, path: &BezPath) {
        self.scene.clip_path(path);
        self.open.push(Open::Clip);
    }

    fn clip_rect(&mut self, rect: Rect) {
        self.scene.clip_rect(&rect);
        self.open.push(Open::Clip);
    }

    fn layer(&mut self, opacity: f32, blend: BlendMode) {
        self.scene.push_layer(blend, opacity.clamp(0.0, 1.0));
        self.open.push(Open::Layer);
    }

    fn fill(&mut self, path: &BezPath, rule: Fill, brush: &Brush) {
        self.set_brush(brush);
        self.scene.fill_path(path, rule);
    }

    fn fill_rect(&mut self, rect: Rect, brush: &Brush) {
        self.set_brush(brush);
        self.scene.fill_rect(&rect);
    }

    fn stroke(&mut self, path: &BezPath, stroke: &Stroke, brush: &Brush) {
        self.set_brush(brush);
        self.scene.stroke_path(path, stroke);
    }

    fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: Color) {
        self.scene.set_paint(Paint::Solid(color), Affine::IDENTITY);
        self.scene.shadow(&rect, radius as f32, blur as f32);
    }

    fn image(&mut self, image: &Image, to: Rect, opacity: f32) {
        let source = self.scene.image_source(image);
        self.picture(source, (image.width(), image.height()), to, opacity);
    }

    #[cfg(feature = "gpu")]
    fn gpu(&self) -> Option<Arc<Gpu>> {
        self.scene.gpu()
    }

    #[cfg(feature = "gpu")]
    fn texture(&mut self, texture: &GpuTexture, to: Rect, opacity: f32) {
        if let Some(source) = self.scene.texture_source(texture) {
            self.picture(source, (texture.width(), texture.height()), to, opacity);
        }
    }

    fn text(&mut self, text: &Text, at: Point, brush: &Brush) {
        self.set_brush(brush);
        for run in text.runs() {
            let line = Point::new(at.x, at.y + f64::from(run.baseline()));
            let line = snap(self.transform, line).to_vec2() + at.to_vec2() - line.to_vec2();
            self.scene
                .set_transform(self.transform * Affine::translate(line));
            self.scene.fill_glyphs(&run);
        }
        self.scene.set_transform(self.transform);
    }
}
