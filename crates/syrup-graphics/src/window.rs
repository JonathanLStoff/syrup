use std::num::NonZeroU32;
use std::sync::Arc;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use vello_common::kurbo::Rect;
use vello_common::peniko::Color;

use crate::gpu::{Gpu, Opening};
use crate::software::SoftwareRenderer;
use crate::{GraphicsContext, GraphicsError};

/// Draws into a window, with the graphics card if there is one.
///
/// Opening a card takes time, so the first window starts with the processor and changes over
/// later. The same happens when a card stops working while the window is open.
pub struct WindowRenderer<W: HasDisplayHandle + HasWindowHandle + Clone> {
    output: Output<W>,
    window: W,
    size: (u32, u32),
    scale: f64,
    background: Color,
    opening: Option<Arc<Opening>>,
}

enum Output<W: HasDisplayHandle + HasWindowHandle> {
    Gpu(Box<gpu::Output>),
    Software(Box<Software<W>>),
}

struct Software<W: HasDisplayHandle + HasWindowHandle> {
    surface: softbuffer::Surface<W, W>,
    renderer: SoftwareRenderer,
    is_empty: bool,
}

impl<W: HasDisplayHandle + HasWindowHandle + Clone> std::fmt::Debug for WindowRenderer<W> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WindowRenderer")
            .field("size", &self.size)
            .field("graphics_card", &self.graphics_card())
            .finish_non_exhaustive()
    }
}

impl<W: HasDisplayHandle + HasWindowHandle + Clone> WindowRenderer<W> {
    /// The size is in pixels. `scale` says how many of them one point has.
    pub fn new(
        window: W,
        size: (u32, u32),
        scale: f64,
        background: Color,
    ) -> Result<Self, GraphicsError> {
        let mut renderer = Self::software(window, size, scale, background)?;
        match Gpu::current() {
            Some(gpu) => renderer.use_card(gpu),
            None => renderer.opening = Opening::start(),
        }
        Ok(renderer)
    }

    fn use_card(&mut self, gpu: Arc<Gpu>) {
        match gpu::Output::new(gpu, &self.window, self.size) {
            Ok(output) => self.output = Output::Gpu(Box::new(output)),
            Err(error) => tracing::warn!("drawing with the processor, because {error}"),
        }
    }

    /// Changes over to the graphics card as soon as it is open.
    fn look_for_card(&mut self) {
        let Some(result) = self.opening.as_ref().and_then(|opening| opening.result()) else {
            return;
        };
        let gpu = match result {
            Ok(gpu) => Some(gpu),
            Err(error) => {
                tracing::warn!("drawing with the processor, because {error}");
                None
            }
        };
        self.opening = None;
        if let Some(gpu) = gpu {
            self.use_card(gpu);
        }
    }

    /// Draws with the processor, even if there is a graphics card.
    pub fn software(
        window: W,
        size: (u32, u32),
        scale: f64,
        background: Color,
    ) -> Result<Self, GraphicsError> {
        let output = software(&window, size, scale, background)?;
        Ok(Self {
            output,
            window,
            size,
            scale,
            background,
            opening: None,
        })
    }

    /// The name of the graphics card that draws, or `None` if the processor does.
    pub fn graphics_card(&self) -> Option<String> {
        match &self.output {
            Output::Gpu(output) => Some(output.name()),
            Output::Software(_) => None,
        }
    }

    /// Follows a new size of the window. Draw everything afterwards.
    pub fn resize(&mut self, size: (u32, u32), scale: f64) {
        self.size = size;
        self.scale = scale;
        match &mut self.output {
            Output::Gpu(output) => output.resize(size),
            Output::Software(output) => {
                output.renderer.resize(size.0, size.1, scale);
                output.is_empty = true;
            }
        }
    }

    /// Draws and shows the window. `areas` are the parts that changed, in points. Without any,
    /// everything is drawn.
    ///
    /// The processor calls `paint` for each area and leaves the rest as it is. The graphics card
    /// draws everything at once. `paint` gets the area to draw.
    ///
    /// Returns `false` if the system has no room for a picture right now. Try again later then.
    pub fn draw(
        &mut self,
        areas: &[Rect],
        mut paint: impl FnMut(&mut dyn GraphicsContext, Rect),
    ) -> Result<bool, GraphicsError> {
        if self.size.0 == 0 || self.size.1 == 0 {
            return Ok(true);
        }
        self.look_for_card();
        let mut paint_all = |context: &mut dyn GraphicsContext| {
            let whole = context.size().to_rect();
            paint(context, whole);
        };
        if let Output::Gpu(output) = &mut self.output {
            match output.draw(self.scale, self.background, &mut paint_all) {
                Ok(is_shown) => return Ok(is_shown),
                Err(error) => tracing::warn!("drawing with the processor, because {error}"),
            }
            self.output = software(&self.window, self.size, self.scale, self.background)?;
            self.opening = Opening::start();
        }
        let Output::Software(output) = &mut self.output else {
            return Ok(false);
        };
        let mut changed = Vec::new();
        if output.is_empty || areas.is_empty() {
            changed.push(output.renderer.draw(None, &mut paint_all));
        } else {
            for area in areas {
                let draw = |context: &mut dyn GraphicsContext| paint(context, *area);
                changed.push(output.renderer.draw(Some(*area), draw));
            }
        }
        show(&mut output.surface, &output.renderer, &changed)?;
        output.is_empty = false;
        Ok(true)
    }
}

fn failed(error: softbuffer::SoftBufferError) -> GraphicsError {
    GraphicsError::Window(error.to_string())
}

fn software<W: HasDisplayHandle + HasWindowHandle + Clone>(
    window: &W,
    (width, height): (u32, u32),
    scale: f64,
    background: Color,
) -> Result<Output<W>, GraphicsError> {
    let context = softbuffer::Context::new(window.clone()).map_err(failed)?;
    Ok(Output::Software(Box::new(Software {
        surface: softbuffer::Surface::new(&context, window.clone()).map_err(failed)?,
        renderer: SoftwareRenderer::new(width, height, scale, background),
        is_empty: true,
    })))
}

fn show<W: HasDisplayHandle + HasWindowHandle>(
    surface: &mut softbuffer::Surface<W, W>,
    renderer: &SoftwareRenderer,
    changed: &[[u32; 4]],
) -> Result<(), GraphicsError> {
    let (width, height) = (renderer.width(), renderer.height());
    if let (Some(width), Some(height)) = (NonZeroU32::new(width), NonZeroU32::new(height)) {
        surface.resize(width, height).map_err(failed)?;
    }
    let damage = changed.iter().filter_map(|[left, top, right, bottom]| {
        Some(softbuffer::Rect {
            x: *left,
            y: *top,
            width: NonZeroU32::new(right.saturating_sub(*left))?,
            height: NonZeroU32::new(bottom.saturating_sub(*top))?,
        })
    });
    let damage: Vec<_> = damage.collect();
    if damage.is_empty() {
        return Ok(());
    }
    let mut buffer = surface.buffer_mut().map_err(failed)?;
    if buffer.age() == 1 {
        for area in changed {
            renderer.copy_argb(*area, &mut buffer);
        }
    } else {
        renderer.copy_argb([0, 0, width, height], &mut buffer);
    }
    buffer.present_with_damage(&damage).map_err(failed)
}

mod gpu {
    use std::sync::Arc;

    use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
    use vello_common::peniko::Color;
    use wgpu::CurrentSurfaceTexture::{Lost, Occluded, Outdated, Suboptimal, Success, Timeout};

    use crate::gpu::{Gpu, GpuPainter};
    use crate::{GraphicsContext, GraphicsError};

    pub(super) struct Output {
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        painter: GpuPainter,
    }

    impl Output {
        pub(super) fn new(
            gpu: Arc<Gpu>,
            window: &(impl HasDisplayHandle + HasWindowHandle),
            (width, height): (u32, u32),
        ) -> Result<Self, GraphicsError> {
            let failed = |error: &dyn std::fmt::Display| GraphicsError::Gpu(error.to_string());
            // SAFETY: `WindowRenderer` keeps the window and drops this surface before it.
            let surface = unsafe {
                let target = wgpu::SurfaceTargetUnsafe::from_display_and_window(window, window)
                    .map_err(|error| failed(&error))?;
                gpu.instance.create_surface_unsafe(target)
            };
            let surface = surface.map_err(|error| failed(&error))?;
            let mut config = surface
                .get_default_config(&gpu.adapter, width.max(1), height.max(1))
                .ok_or_else(|| failed(&"it does not reach this window"))?;
            let formats = surface.get_capabilities(&gpu.adapter).formats;
            let is_plain = |format: &wgpu::TextureFormat| {
                use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};
                matches!(format, Bgra8Unorm | Rgba8Unorm)
            };
            config.format = formats
                .into_iter()
                .find(is_plain)
                .ok_or_else(|| failed(&"it has no usable color format"))?;
            config.present_mode = wgpu::PresentMode::AutoNoVsync;
            surface.configure(&gpu.device, &config);
            Ok(Self {
                surface,
                painter: GpuPainter::new(Arc::clone(&gpu), config.format),
                config,
            })
        }

        pub(super) fn name(&self) -> String {
            self.painter.gpu.name()
        }

        pub(super) fn resize(&mut self, (width, height): (u32, u32)) {
            self.config.width = width.max(1);
            self.config.height = height.max(1);
            self.configure();
        }

        fn configure(&self) {
            self.surface
                .configure(&self.painter.gpu.device, &self.config);
        }

        /// Returns `false` if the window has no room for a picture.
        pub(super) fn draw(
            &mut self,
            scale: f64,
            background: Color,
            paint: &mut dyn FnMut(&mut dyn GraphicsContext),
        ) -> Result<bool, GraphicsError> {
            let mut frame = self.surface.get_current_texture();
            if matches!(frame, Outdated) {
                self.configure();
                frame = self.surface.get_current_texture();
            }
            let is_old = matches!(frame, Suboptimal(_));
            let texture = match frame {
                Success(texture) | Suboptimal(texture) => texture,
                Timeout | Occluded | Outdated => return Ok(false),
                Lost => return Err(GraphicsError::Gpu("the window lost it".to_owned())),
                _ => return Err(GraphicsError::Gpu("the window refused it".to_owned())),
            };
            let view = texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            self.painter.draw(&view, scale, background, paint)?;
            self.painter.gpu.queue.present(texture);
            if self.painter.gpu.is_lost() {
                return Err(GraphicsError::Gpu("it stopped working".to_owned()));
            }
            if is_old {
                self.configure();
            }
            Ok(true)
        }
    }
}
