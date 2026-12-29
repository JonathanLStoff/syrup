use std::sync::Arc;

use vello_common::kurbo::Rect;

use crate::context::next_id;
use crate::software::side;
use crate::{Gpu, GraphicsContext, GraphicsError};

/// A picture on the graphics card that your own passes draw.
///
/// The colors are multiplied by alpha, in the format [`GpuTexture::FORMAT`].
#[derive(Clone, Debug)]
pub struct GpuTexture {
    pub(crate) id: u64,
    pub(crate) gpu: Arc<Gpu>,
    pub(crate) view: wgpu::TextureView,
}

impl GpuTexture {
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    /// The size is in pixels. Render passes and compute passes can both write to it.
    pub fn new(gpu: &Arc<Gpu>, width: u32, height: u32) -> Self {
        let most = gpu.device.limits().max_texture_dimension_2d;
        let size = wgpu::Extent3d {
            width: u32::from(side(width)).min(most),
            height: u32::from(side(height)).min(most),
            depth_or_array_layers: 1,
        };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        let texture = gpu.texture(size, Self::FORMAT, usage);
        Self {
            id: next_id(),
            gpu: Arc::clone(gpu),
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn width(&self) -> u32 {
        self.view.texture().width()
    }

    pub fn height(&self) -> u32 {
        self.view.texture().height()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Wgsl,
    #[cfg(feature = "glsl")]
    Glsl,
}

const CORNERS: &str = "
@vertex fn corner(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let at = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(at * 2.0 - 1.0, 0.0, 1.0);
}
";

const WGSL_START: &str = "
struct View { size: vec2<f32>, scale: f32, time: f32 }
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<storage, read> data: array<f32>;
@fragment fn main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let result = clamp(color(at.xy / view.scale), vec4<f32>(0.0), vec4<f32>(1.0));
    return vec4<f32>(result.rgb * result.a, result.a);
}
";

#[cfg(feature = "glsl")]
const GLSL_START: &str = "#version 450
layout(set = 0, binding = 0) uniform View { vec2 size; float scale; float time; };
layout(set = 0, binding = 1) readonly buffer Data { float data[]; };
layout(location = 0) out vec4 result;
";

#[cfg(feature = "glsl")]
const GLSL_END: &str = "
void main() {
    vec4 shade = clamp(color(gl_FragCoord.xy / scale), vec4(0.0), vec4(1.0));
    result = vec4(shade.rgb * shade.a, shade.a);
}
";

/// A program for the graphics card that gives every point of a rectangle its color.
///
/// The source is WGSL with a function `fn color(at: vec2<f32>) -> vec4<f32>`. `at` is in points
/// from the top left, and the result is red, green, blue and alpha from 0 to 1. It can use
/// `view.size` in points, `view.time` in seconds, `view.scale` in pixels per point, and the numbers
/// in `data`.
///
/// ```
/// syrup_graphics::Shader::new("
///     fn color(at: vec2<f32>) -> vec4<f32> {
///         let level = data[u32(at.x / view.size.x * f32(arrayLength(&data)))];
///         return vec4<f32>(1.0, 0.6, 0.0, level);
///     }
/// ");
/// ```
#[derive(Debug)]
pub struct Shader {
    language: Language,
    source: String,
    built: Option<Built>,
}

#[derive(Debug)]
struct Built {
    gpu: Arc<Gpu>,
    program: Result<Program, String>,
}

#[derive(Debug)]
struct Program {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::Buffer,
    data: wgpu::Buffer,
    texture: Option<GpuTexture>,
}

impl Shader {
    pub fn new(wgsl: impl Into<String>) -> Self {
        Self::with(Language::Wgsl, wgsl.into())
    }

    /// Takes GLSL with a function `vec4 color(vec2 at)`. `size`, `time`, `scale` and `data` have
    /// the same meaning as in WGSL.
    #[cfg(feature = "glsl")]
    pub fn from_glsl(glsl: impl Into<String>) -> Self {
        Self::with(Language::Glsl, glsl.into())
    }

    fn with(language: Language, source: String) -> Self {
        Self {
            language,
            source,
            built: None,
        }
    }

    /// Fills a rectangle. Returns `Ok(false)` if the processor draws, so that the caller can draw
    /// something else. An error says what is wrong with the program.
    ///
    /// `time` is in seconds.
    pub fn draw(
        &mut self,
        graphics: &mut dyn GraphicsContext,
        to: Rect,
        time: f32,
        data: &[f32],
    ) -> Result<bool, GraphicsError> {
        let Some(gpu) = graphics.gpu() else {
            return Ok(false);
        };
        if to.width() <= 0.0 || to.height() <= 0.0 {
            return Ok(true);
        }
        if !self
            .built
            .as_ref()
            .is_some_and(|built| Arc::ptr_eq(&built.gpu, &gpu))
        {
            self.built = Some(Built {
                program: Program::build(&gpu, self.language, &self.source),
                gpu,
            });
        }
        let Some(Built { gpu, program }) = &mut self.built else {
            return Ok(false);
        };
        let program = program
            .as_mut()
            .map_err(|error| GraphicsError::Shader(error.clone()))?;
        let texture = program.run(gpu, to, graphics.scale(), time, data);
        graphics.texture(texture, to, 1.0);
        Ok(true)
    }
}

fn bytes(numbers: &[f32]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

fn data_buffer(gpu: &Gpu, count: usize) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (count.max(1).next_power_of_two() * 4) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Program {
    fn build(gpu: &Gpu, language: Language, source: &str) -> Result<Self, String> {
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = |source| {
            gpu.device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("shader"),
                    source,
                })
        };
        let corners = module(wgpu::ShaderSource::Wgsl(CORNERS.into()));
        let colors = module(match language {
            Language::Wgsl => wgpu::ShaderSource::Wgsl(format!("{source}{WGSL_START}").into()),
            #[cfg(feature = "glsl")]
            Language::Glsl => wgpu::ShaderSource::Glsl {
                shader: format!("{GLSL_START}{source}{GLSL_END}").into(),
                stage: wgpu::naga::ShaderStage::Fragment,
                defines: &[],
            },
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
            ],
        };
        let layout = gpu.device.create_bind_group_layout(&layout);
        let layout = wgpu::PipelineLayoutDescriptor {
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        };
        let layout = gpu.device.create_pipeline_layout(&layout);
        let pipeline = wgpu::RenderPipelineDescriptor {
            label: Some("shader"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &corners,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &colors,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                targets: &[Some(GpuTexture::FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        };
        let pipeline = gpu.device.create_render_pipeline(&pipeline);
        if let Some(error) = pollster::block_on(scope.pop()) {
            return Err(error.to_string());
        }
        let view = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            pipeline,
            view,
            data: data_buffer(gpu, 1),
            texture: None,
        })
    }

    fn run(
        &mut self,
        gpu: &Arc<Gpu>,
        to: Rect,
        scale: f64,
        time: f32,
        data: &[f32],
    ) -> &GpuTexture {
        let pixels = |points: f64| (points * scale).ceil().max(1.0) as u32;
        let (width, height) = (pixels(to.width()), pixels(to.height()));
        let old = self.texture.take();
        let old = old.filter(|old| (old.width(), old.height()) == (width, height));
        let texture = old.unwrap_or_else(|| GpuTexture::new(gpu, width, height));

        let count = data.len().max(1);
        let size = (count * 4) as u64;
        if self.data.size() < size {
            self.data = data_buffer(gpu, count);
        }
        let numbers = if data.is_empty() { &[0.0] } else { data };
        gpu.queue.write_buffer(&self.data, 0, &bytes(numbers));
        let view = [to.width() as f32, to.height() as f32, scale as f32, time];
        gpu.queue.write_buffer(&self.view, 0, &bytes(&view));

        let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.view.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.data,
                        offset: 0,
                        size: std::num::NonZeroU64::new(size),
                    }),
                },
            ],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shader"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: texture.view(),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
        self.texture.insert(texture)
    }
}
