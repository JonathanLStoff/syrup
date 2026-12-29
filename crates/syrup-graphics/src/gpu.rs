use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak, mpsc};
#[cfg(feature = "window")]
use std::{sync::OnceLock, thread::JoinHandle};

use vello_common::TextureId;
use vello_common::kurbo::{Affine, BezPath, Rect, Size, Stroke};
use vello_common::paint::{ImageSource, TextureRegion};
use vello_common::peniko::{BlendMode, Color, Fill};
use vello_common::pixmap::Pixmap;
use vello_common::reset::ResetOptions;
use vello_gpu::{
    ClearSettings, ProbeFeature, RenderOptions, RenderSize, RenderTarget, RenderTargetConfig,
    Resources, TargetInit, TextureBindings, WgpuProbeStatus,
};

use crate::context::{Canvas, GraphicsContext, Image, Paint, Scene, scene_methods};
use crate::software::side;
use crate::{GpuTexture, GraphicsError};

/// Tried one by one, because each takes time to start.
#[cfg(windows)]
const BACKENDS: &[wgpu::Backends] = &[wgpu::Backends::DX12];
#[cfg(not(windows))]
const BACKENDS: &[wgpu::Backends] = &[
    wgpu::Backends::METAL,
    wgpu::Backends::VULKAN,
    #[cfg(target_os = "android")]
    wgpu::Backends::GL,
];

#[cfg(any(windows, target_vendor = "apple"))]
use new_instance as instance;

/// Keeps every driver loaded until the process ends. Drivers here leave code behind that runs when
/// a thread ends, and the process crashes if the driver is gone by then.
#[cfg(not(any(windows, target_vendor = "apple")))]
fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    static LOADED: Mutex<Vec<(wgpu::Backends, wgpu::Instance)>> = Mutex::new(Vec::new());
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, instance)) = loaded.iter().find(|(loaded, _)| *loaded == backends) {
        return instance.clone();
    }
    let instance = new_instance(backends);
    loaded.push((backends, instance.clone()));
    instance
}

fn new_instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut description = wgpu::InstanceDescriptor::new_without_display_handle();
    description.backends = backends;
    description.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    wgpu::Instance::new(description)
}

static SHARED: Mutex<Weak<Gpu>> = Mutex::new(Weak::new());

/// A graphics card that opens on a thread of its own. The thread ends before this is gone,
/// because a host can unload the plugin after that.
#[cfg(feature = "window")]
pub(crate) struct Opening {
    result: Arc<OnceLock<Result<Arc<Gpu>, GraphicsError>>>,
    thread: Option<JoinHandle<()>>,
}

#[cfg(feature = "window")]
impl Opening {
    /// Joins a card that already opens for another window.
    pub(crate) fn start() -> Option<Arc<Self>> {
        static OPENING: Mutex<Weak<Opening>> = Mutex::new(Weak::new());
        let mut current = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(opening) = current.upgrade().filter(|opening| opening.is_useful()) {
            return Some(opening);
        }
        let result = Arc::new(OnceLock::new());
        let answer = Arc::clone(&result);
        let thread = std::thread::Builder::new().name("SYRUP graphics".to_owned());
        let thread = thread.spawn(move || {
            let _ = answer.set(Gpu::shared());
        });
        let opening = Arc::new(Self {
            result,
            thread: Some(thread.ok()?),
        });
        *current = Arc::downgrade(&opening);
        Some(opening)
    }

    fn is_useful(&self) -> bool {
        self.result()
            .is_none_or(|gpu| gpu.is_ok_and(|gpu| !gpu.is_lost()))
    }

    /// `None` while the card still opens.
    pub(crate) fn result(&self) -> Option<Result<Arc<Gpu>, &GraphicsError>> {
        self.result.get().map(|gpu| gpu.as_ref().map(Arc::clone))
    }
}

#[cfg(feature = "window")]
impl Drop for Opening {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the test picture of a graphics card contains.
const DRAWN: &[ProbeFeature] = &[
    ProbeFeature::SolidRect,
    ProbeFeature::AlphaBlending,
    ProbeFeature::LinearGradient,
    ProbeFeature::RadialGradient,
    ProbeFeature::SweepGradient,
    ProbeFeature::ImageBilinear,
    ProbeFeature::OpacityLayer,
    ProbeFeature::Blending,
    ProbeFeature::Transformed,
    ProbeFeature::DepthBuffer,
    ProbeFeature::BlurredRoundedRect,
];

/// The graphics card. All windows of a plugin share one, and it is let go with the last of them.
#[derive(Debug)]
pub struct Gpu {
    #[cfg(feature = "window")]
    pub(crate) instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    is_lost: Arc<AtomicBool>,
}

impl Gpu {
    /// The shared graphics card, or a new connection to it if the last one broke.
    ///
    /// The first call can take a second.
    pub fn shared() -> Result<Arc<Self>, GraphicsError> {
        let mut shared = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(gpu) = shared.upgrade().filter(|gpu| !gpu.is_lost()) {
            return Ok(gpu);
        }
        let gpu = Arc::new(Self::open()?);
        *shared = Arc::downgrade(&gpu);
        Ok(gpu)
    }

    /// The shared graphics card, if it is open already.
    #[cfg(feature = "window")]
    pub(crate) fn current() -> Option<Arc<Self>> {
        let shared = SHARED.try_lock().ok()?;
        shared.upgrade().filter(|gpu| !gpu.is_lost())
    }

    fn open() -> Result<Self, GraphicsError> {
        let mut problem = String::new();
        let here = wgpu::Instance::enabled_backend_features();
        for backends in BACKENDS.iter().map(|backend| *backend & here) {
            if backends.is_empty() {
                continue;
            }
            let gpu = pollster::block_on(Self::connect(instance(backends)));
            match gpu.and_then(|gpu| gpu.check().map(|()| gpu)) {
                Ok(gpu) => return Ok(gpu),
                Err(error) => problem = error,
            }
        }
        Err(GraphicsError::Gpu(problem))
    }

    async fn connect(instance: wgpu::Instance) -> Result<Self, String> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        };
        let adapter = instance.request_adapter(&options).await;
        let adapter = adapter.map_err(|error| error.to_string())?;
        if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
            return Err("this computer only imitates one".to_owned());
        }
        let device = adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("SYRUP"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        });
        let (device, queue) = device.await.map_err(|error| error.to_string())?;
        let is_lost = Arc::new(AtomicBool::new(false));
        device.set_device_lost_callback({
            let is_lost = Arc::clone(&is_lost);
            move |_, _| is_lost.store(true, Ordering::Release)
        });
        device.on_uncaptured_error(Arc::new({
            let is_lost = Arc::clone(&is_lost);
            move |error| {
                tracing::error!("the graphics card failed: {error}");
                is_lost.store(true, Ordering::Release);
            }
        }));
        Ok(Self {
            #[cfg(feature = "window")]
            instance,
            adapter,
            device,
            queue,
            is_lost,
        })
    }

    /// Draws a small test picture, because some drivers fail without saying so.
    fn check(&self) -> Result<(), String> {
        let config = RenderTargetConfig {
            format: wgpu::TextureFormat::Bgra8Unorm,
            width: 64,
            height: 64,
        };
        let (mut renderer, _) = vello_gpu::Renderer::new(&self.device, &self.queue, &config);
        let pending = renderer.probe(DRAWN, true);
        let pending = pending.map_err(|error| error.to_string())?;
        let waited = self.device.poll(wgpu::PollType::wait_indefinitely());
        waited.map_err(|error| error.to_string())?;
        match pending.try_finish() {
            Ok(WgpuProbeStatus::Complete(result)) if result.is_success() => Ok(()),
            _ => Err(format!("{} draws wrong pictures", self.name())),
        }
    }

    pub fn name(&self) -> String {
        self.adapter.get_info().name
    }

    pub(crate) fn is_lost(&self) -> bool {
        self.is_lost.load(Ordering::Acquire)
    }

    /// Draws a picture and reads it back, as red, green, blue and alpha bytes with the colors
    /// multiplied by alpha. The size is in pixels.
    pub fn draw_pixels(
        self: &Arc<Self>,
        (width, height): (u32, u32),
        scale: f64,
        background: Color,
        paint: impl FnOnce(&mut dyn GraphicsContext),
    ) -> Result<Vec<u8>, GraphicsError> {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let size = wgpu::Extent3d {
            width: side(width).into(),
            height: side(height).into(),
            depth_or_array_layers: 1,
        };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let texture = self.texture(size, format, usage);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        GpuPainter::new(Arc::clone(self), format).draw(&view, scale, background, paint)?;

        let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let target = wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), target, size);
        self.queue.submit([encoder.finish()]);
        let failed = |error: &dyn std::fmt::Display| GraphicsError::Gpu(error.to_string());
        let (sender, result) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        let waited = self.device.poll(wgpu::PollType::wait_indefinitely());
        waited.map_err(|error| failed(&error))?;
        let mapped = result.recv().map_err(|error| failed(&error))?;
        mapped.map_err(|error| failed(&error))?;
        let bytes = buffer
            .get_mapped_range(..)
            .map_err(|error| failed(&error))?;
        let rows = bytes.chunks_exact(row as usize);
        Ok(rows
            .flat_map(|row| &row[..size.width as usize * 4])
            .copied()
            .collect())
    }

    pub(crate) fn texture(
        &self,
        size: wgpu::Extent3d,
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }

    fn upload(&self, pixels: &Pixmap) -> wgpu::TextureView {
        let size = wgpu::Extent3d {
            width: pixels.width().into(),
            height: pixels.height().into(),
            depth_or_array_layers: 1,
        };
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let texture = self.texture(size, wgpu::TextureFormat::Rgba8Unorm, usage);
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * 4),
            rows_per_image: None,
        };
        let bytes = pixels.data_as_u8_slice();
        self.queue
            .write_texture(texture.as_image_copy(), bytes, layout, size);
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }
}

/// An image on the graphics card, until its pixels in memory are gone.
struct Uploaded {
    source: Weak<Pixmap>,
    view: wgpu::TextureView,
}

struct GpuScene<'a> {
    scene: &'a mut vello_gpu::Scene,
    resources: &'a mut Resources,
    gpu: &'a Arc<Gpu>,
    images: &'a mut HashMap<u64, Uploaded>,
    bindings: &'a mut TextureBindings,
}

impl Scene for GpuScene<'_> {
    scene_methods!();

    fn image_source(&mut self, image: &Image) -> ImageSource {
        self.images.entry(image.id).or_insert_with(|| Uploaded {
            source: Arc::downgrade(&image.pixels),
            view: self.gpu.upload(&image.pixels),
        });
        let is_transparent = image.pixels.may_have_transparency();
        ImageSource::external_texture(TextureId(image.id), TextureRegion::Full, is_transparent)
    }

    fn gpu(&self) -> Option<Arc<Gpu>> {
        Some(Arc::clone(self.gpu))
    }

    fn texture_source(&mut self, texture: &GpuTexture) -> Option<ImageSource> {
        if !Arc::ptr_eq(&texture.gpu, self.gpu) {
            return None;
        }
        let id = TextureId(texture.id);
        self.bindings.insert(id, texture.view.clone());
        Some(ImageSource::external_texture(id, TextureRegion::Full, true))
    }
}

/// Draws into textures of one format.
pub(crate) struct GpuPainter {
    pub(crate) gpu: Arc<Gpu>,
    format: wgpu::TextureFormat,
    renderer: Option<(vello_gpu::Renderer, Resources)>,
    scene: vello_gpu::Scene,
    depth: Option<(RenderSize, wgpu::TextureView)>,
    images: HashMap<u64, Uploaded>,
}

impl GpuPainter {
    pub(crate) fn new(gpu: Arc<Gpu>, format: wgpu::TextureFormat) -> Self {
        Self {
            gpu,
            format,
            renderer: None,
            scene: vello_gpu::Scene::new(1, 1),
            depth: None,
            images: HashMap::new(),
        }
    }

    pub(crate) fn draw(
        &mut self,
        view: &wgpu::TextureView,
        scale: f64,
        background: Color,
        paint: impl FnOnce(&mut dyn GraphicsContext),
    ) -> Result<(), GraphicsError> {
        let texture = view.texture();
        let (width, height) = (side(texture.width()), side(texture.height()));
        self.scene.reset_with(ResetOptions {
            size: Some((width, height)),
            ..ResetOptions::default()
        });
        self.images
            .retain(|_, image| image.source.strong_count() > 0);
        let (renderer, resources) = self.renderer.get_or_insert_with(|| {
            let config = RenderTargetConfig {
                format: self.format,
                width,
                height,
            };
            vello_gpu::Renderer::new(&self.gpu.device, &self.gpu.queue, &config)
        });
        let mut bindings = TextureBindings::new();
        let scene = GpuScene {
            scene: &mut self.scene,
            resources,
            gpu: &self.gpu,
            images: &mut self.images,
            bindings: &mut bindings,
        };
        let size = Size::new(f64::from(width) / scale, f64::from(height) / scale);
        let mut canvas = Canvas::new(scene, size, scale, Affine::scale(scale));
        paint(&mut canvas);
        canvas.finish();

        let size = RenderSize { width, height };
        let is_fitting = |(old, _): &(RenderSize, _)| (old.width, old.height) == (width, height);
        if !self.depth.as_ref().is_some_and(is_fitting) {
            self.depth = Some((size, renderer.create_depth_texture_view(&size)));
        }
        for (id, image) in &self.images {
            bindings.insert(TextureId(*id), image.view.clone());
        }
        let target = RenderTarget {
            view,
            depth_view: self.depth.as_ref().map(|(_, view)| view),
        };
        let mut options = RenderOptions::default();
        options.target_init = TargetInit::Clear(ClearSettings::Viewport { color: background });
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let result = renderer.render(
            &self.scene,
            resources,
            &mut encoder,
            target,
            &bindings,
            options,
        );
        self.gpu.queue.submit([encoder.finish()]);
        result.map_err(|error| GraphicsError::Gpu(error.to_string()))
    }
}
