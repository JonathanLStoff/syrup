use vello_common::kurbo::{Affine, BezPath, Rect, Size, Stroke};
use vello_common::paint::ImageSource;
use vello_common::peniko::{BlendMode, Color, Fill};
use vello_common::reset::ResetOptions;
use vello_cpu::{PixmapMut, RasterizerSettings, RenderContext, Resources, TargetInit};

use crate::context::{Canvas, GraphicsContext, Image, Paint, Scene, scene_methods};

struct CpuScene<'a> {
    scene: &'a mut RenderContext,
    resources: &'a mut Resources,
}

impl Scene for CpuScene<'_> {
    scene_methods!();

    fn image_source(&mut self, image: &Image) -> ImageSource {
        ImageSource::Pixmap(image.pixels.clone())
    }

    #[cfg(feature = "gpu")]
    fn gpu(&self) -> Option<std::sync::Arc<crate::Gpu>> {
        None
    }

    #[cfg(feature = "gpu")]
    fn texture_source(&mut self, _texture: &crate::GpuTexture) -> Option<ImageSource> {
        None
    }
}

/// Draws with the processor into pixels in memory.
#[derive(Debug)]
pub struct SoftwareRenderer {
    scene: RenderContext,
    resources: Resources,
    pixels: Vec<u8>,
    size: (u16, u16),
    scale: f64,
    background: Color,
}

pub(crate) fn side(length: u32) -> u16 {
    u16::try_from(length.max(1)).unwrap_or(u16::MAX)
}

impl SoftwareRenderer {
    /// The size is in pixels. `scale` says how many of them one point has.
    pub fn new(width: u32, height: u32, scale: f64, background: Color) -> Self {
        let size = (side(width), side(height));
        let mut renderer = Self {
            scene: RenderContext::new(size.0, size.1),
            resources: Resources::new(),
            pixels: Vec::new(),
            size,
            scale,
            background,
        };
        renderer.resize(width, height, scale);
        renderer
    }

    /// Changes the size. The next [`SoftwareRenderer::draw`] has to draw everything.
    pub fn resize(&mut self, width: u32, height: u32, scale: f64) {
        self.size = (side(width), side(height));
        self.scale = scale;
        self.pixels.clear();
        let count = usize::from(self.size.0) * usize::from(self.size.1);
        self.pixels.resize(count * 4, 0);
    }

    pub fn width(&self) -> u32 {
        self.size.0.into()
    }

    pub fn height(&self) -> u32 {
        self.size.1.into()
    }

    /// The pixels as red, green, blue and alpha bytes, with the colors multiplied by alpha.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Draws everything, or only `area`, which is in points. The rest keeps its pixels.
    ///
    /// Returns the changed pixels as left, top, right and bottom.
    pub fn draw(
        &mut self,
        area: Option<Rect>,
        paint: impl FnOnce(&mut dyn GraphicsContext),
    ) -> [u32; 4] {
        let (width, height) = (f64::from(self.size.0), f64::from(self.size.1));
        let whole = Rect::new(0.0, 0.0, width, height);
        let area = area.map_or(whole, |area| {
            let pixels = Rect::new(
                area.x0 * self.scale,
                area.y0 * self.scale,
                area.x1 * self.scale,
                area.y1 * self.scale,
            );
            pixels.expand().intersect(whole)
        });
        let [left, top, right, bottom] = [area.x0, area.y0, area.x1, area.y1].map(|at| at as u16);
        let changed = [left, top, right, bottom].map(u32::from);
        if left >= right || top >= bottom {
            return changed;
        }
        self.scene.reset_with(ResetOptions {
            size: Some((right - left, bottom - top)),
            ..ResetOptions::default()
        });
        let origin = Affine::translate((-area.x0, -area.y0)) * Affine::scale(self.scale);
        let size = Size::new(width / self.scale, height / self.scale);
        let scene = CpuScene {
            scene: &mut self.scene,
            resources: &mut self.resources,
        };
        let mut canvas = Canvas::new(scene, size, self.scale, origin);
        paint(&mut canvas);
        canvas.finish();
        self.scene.flush();

        let is_whole = area == whole;
        if !is_whole {
            self.clear(left, top, right, bottom);
        }
        let settings = RasterizerSettings {
            target_init: if is_whole {
                TargetInit::Clear(self.background)
            } else {
                TargetInit::SrcOver
            },
            offset: (left.into(), top.into()),
            ..RasterizerSettings::default()
        };
        if let Some(target) = PixmapMut::new(self.size.0, self.size.1, &mut self.pixels) {
            self.scene
                .render_with(target, &mut self.resources, settings);
        }
        changed
    }

    fn clear(&mut self, left: u16, top: u16, right: u16, bottom: u16) {
        let color = self.background.premultiply().to_rgba8();
        let color = [color.r, color.g, color.b, color.a];
        let row = usize::from(self.size.0) * 4;
        for y in usize::from(top)..usize::from(bottom) {
            let row = &mut self.pixels[y * row..][usize::from(left) * 4..usize::from(right) * 4];
            for pixel in row.as_chunks_mut::<4>().0 {
                *pixel = color;
            }
        }
    }

    /// Copies pixels as `0xAARRGGBB` numbers, which is what windows take.
    pub fn copy_argb(&self, [left, top, right, bottom]: [u32; 4], target: &mut [u32]) {
        let width = usize::from(self.size.0);
        let columns = left as usize..right as usize;
        for y in top as usize..bottom as usize {
            let source = &self.pixels[y * width * 4..][columns.start * 4..columns.end * 4];
            let target = &mut target[y * width..][columns.clone()];
            for (target, [red, green, blue, alpha]) in target.iter_mut().zip(source.as_chunks().0) {
                *target = u32::from_be_bytes([*alpha, *red, *green, *blue]);
            }
        }
    }
}
