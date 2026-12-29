//! Reads and draws SVG images.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use resvg::tiny_skia::{PathSegment, Pixmap, Transform};
use resvg::usvg::{self, fontdb};
use vello_common::kurbo::{
    self, Affine, BezPath, Cap, Join, Point, Rect, Shape, Size, Stroke, StrokeOpts, Vec2,
};
use vello_common::peniko::{
    BlendMode, Color, ColorStop, Compose, Extend, Fill, Gradient, ImageAlphaType,
    InterpolationAlphaSpace, Mix,
};

use crate::text::DEFAULT_FONT;
use crate::{Brush, GraphicsContext, GraphicsError, Image};

/// The deepest groups in groups, so that a hostile file cannot fill the stack.
const DEEPEST: u32 = 128;
/// The deepest SVG images in SVG images.
const DEEPEST_IMAGES: u32 = 3;
/// The most pixels of one picture, which take 256 MB.
const MOST_PIXELS: u64 = 64 << 20;
/// The longest side of a part that is kept as pixels.
const LONGEST_PART: f64 = 4096.0;

/// An SVG image. Copies share the same shapes.
///
/// Scripts do not run, and links to files and websites have no effect. Pictures inside of the file
/// work, and so does text: in its own font if you give that with [`Svg::read_with_fonts`], or else
/// in Inter.
#[derive(Clone)]
pub struct Svg(Arc<Parts>);

struct Parts {
    tree: usvg::Tree,
    steps: Vec<Step>,
}

impl std::fmt::Debug for Svg {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Svg")
            .field("size", &self.size())
            .finish_non_exhaustive()
    }
}

enum Step {
    Save(Affine),
    Restore,
    Clip(BezPath),
    Layer(f32, BlendMode),
    Fill(BezPath, Fill, Brush),
    Stroke(BezPath, Stroke, Brush),
    Pixels(Box<Part>),
}

/// A part with effects that only pixels can show, such as filters and masks.
struct Part {
    /// The way from the top of the tree to the part.
    way: Vec<usize>,
    /// From the part to the whole image.
    place: Transform,
    /// Its area in the whole image.
    area: Rect,
    /// The pixels of the last scale.
    pixels: Mutex<Option<Image>>,
}

/// The part has something that a [`GraphicsContext`] cannot draw.
struct NeedsPixels;

fn affine(transform: Transform) -> Affine {
    let Transform {
        sx,
        kx,
        ky,
        sy,
        tx,
        ty,
    } = transform;
    Affine::new([sx, ky, kx, sy, tx, ty].map(f64::from))
}

fn shape(path: &resvg::tiny_skia::Path) -> BezPath {
    let point = |point: resvg::tiny_skia::Point| Point::new(point.x.into(), point.y.into());
    let mut shape = BezPath::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(to) => shape.move_to(point(to)),
            PathSegment::LineTo(to) => shape.line_to(point(to)),
            PathSegment::QuadTo(by, to) => shape.quad_to(point(by), point(to)),
            PathSegment::CubicTo(by, and, to) => {
                shape.curve_to(point(by), point(and), point(to));
            }
            PathSegment::Close => shape.close_path(),
        }
    }
    shape
}

fn blend(mode: usvg::BlendMode) -> BlendMode {
    let mix = match mode {
        usvg::BlendMode::PlusLighter => {
            return BlendMode::new(Mix::Normal, Compose::PlusLighter);
        }
        usvg::BlendMode::Normal => Mix::Normal,
        usvg::BlendMode::Multiply => Mix::Multiply,
        usvg::BlendMode::Screen => Mix::Screen,
        usvg::BlendMode::Overlay => Mix::Overlay,
        usvg::BlendMode::Darken => Mix::Darken,
        usvg::BlendMode::Lighten => Mix::Lighten,
        usvg::BlendMode::ColorDodge => Mix::ColorDodge,
        usvg::BlendMode::ColorBurn => Mix::ColorBurn,
        usvg::BlendMode::HardLight => Mix::HardLight,
        usvg::BlendMode::SoftLight => Mix::SoftLight,
        usvg::BlendMode::Difference => Mix::Difference,
        usvg::BlendMode::Exclusion => Mix::Exclusion,
        usvg::BlendMode::Hue => Mix::Hue,
        usvg::BlendMode::Saturation => Mix::Saturation,
        usvg::BlendMode::Color => Mix::Color,
        usvg::BlendMode::Luminosity => Mix::Luminosity,
    };
    BlendMode::new(mix, Compose::SrcOver)
}

fn color(color: usvg::Color, opacity: f32) -> Color {
    Color::from_rgb8(color.red, color.green, color.blue).with_alpha(opacity)
}

fn gradient(base: &usvg::BaseGradient, gradient: Gradient, opacity: f32) -> Gradient {
    let stops: Vec<ColorStop> = base
        .stops()
        .iter()
        .map(|stop| ColorStop {
            offset: stop.offset().get(),
            color: color(stop.color(), stop.opacity().get() * opacity).into(),
        })
        .collect();
    let mut gradient = gradient.with_stops(stops.as_slice());
    gradient.interpolation_alpha_space = InterpolationAlphaSpace::Unpremultiplied;
    gradient.extend = match base.spread_method() {
        usvg::SpreadMethod::Pad => Extend::Pad,
        usvg::SpreadMethod::Reflect => Extend::Reflect,
        usvg::SpreadMethod::Repeat => Extend::Repeat,
    };
    gradient
}

/// The line of a linear gradient after a transform. Its colors stay at a right angle to it, which
/// a transform of both ends would not keep.
fn transformed_line(transform: Affine, start: Point, end: Point) -> Option<(Point, Point)> {
    let line = end - start;
    if transform.determinant().abs() < 1e-12 || line.hypot2() == 0.0 {
        return None;
    }
    let [a, b, c, d, _, _] = transform.inverse().as_coeffs();
    let slope = line / line.hypot2();
    let slope = Vec2::new(a * slope.x + b * slope.y, c * slope.x + d * slope.y);
    let start = transform * start;
    Some((start, start + slope / slope.hypot2()))
}

/// A brush, with the transform that only it needs.
fn brush(paint: &usvg::Paint, opacity: f32) -> Result<(Brush, Affine), NeedsPixels> {
    match paint {
        usvg::Paint::Color(plain) => Ok((color(*plain, opacity).into(), Affine::IDENTITY)),
        usvg::Paint::LinearGradient(linear) => {
            let [x1, y1, x2, y2] =
                [linear.x1(), linear.y1(), linear.x2(), linear.y2()].map(f64::from);
            let transform = affine(linear.transform());
            let (start, end) = transformed_line(transform, Point::new(x1, y1), Point::new(x2, y2))
                .ok_or(NeedsPixels)?;
            let line = Gradient::new_linear(start, end);
            let gradient = gradient(linear, line, opacity);
            Ok((gradient.into(), Affine::IDENTITY))
        }
        usvg::Paint::RadialGradient(radial) => {
            let transform = affine(radial.transform());
            if transform.determinant().abs() < 1e-12 {
                return Err(NeedsPixels);
            }
            let focus = Point::new(radial.fx().into(), radial.fy().into());
            let center = Point::new(radial.cx().into(), radial.cy().into());
            let (inner, outer) = (radial.fr().get(), radial.r().get());
            if f64::from(outer) <= center.distance(focus) + f64::from(inner) {
                return Err(NeedsPixels);
            }
            let circles = Gradient::new_two_point_radial(focus, inner, center, outer);
            Ok((gradient(radial, circles, opacity).into(), transform))
        }
        usvg::Paint::Pattern(_) => Err(NeedsPixels),
    }
}

fn rule(rule: usvg::FillRule) -> Fill {
    match rule {
        usvg::FillRule::NonZero => Fill::NonZero,
        usvg::FillRule::EvenOdd => Fill::EvenOdd,
    }
}

struct Builder {
    steps: Vec<Step>,
    view: Rect,
}

impl Builder {
    fn push_fill(&mut self, path: BezPath, rule: Fill, brush: Brush, transform: Affine) {
        if transform == Affine::IDENTITY {
            self.steps.push(Step::Fill(path, rule, brush));
        } else {
            let path = transform.inverse() * path;
            self.steps.push(Step::Save(transform));
            self.steps.push(Step::Fill(path, rule, brush));
            self.steps.push(Step::Restore);
        }
    }

    fn fill(&mut self, path: &usvg::Path) -> Result<(), NeedsPixels> {
        if let Some(fill) = path.fill() {
            let (brush, transform) = brush(fill.paint(), fill.opacity().get())?;
            self.push_fill(shape(path.data()), rule(fill.rule()), brush, transform);
        }
        Ok(())
    }

    fn stroke(&mut self, path: &usvg::Path) -> Result<(), NeedsPixels> {
        let Some(stroke) = path.stroke() else {
            return Ok(());
        };
        let join = match stroke.linejoin() {
            usvg::LineJoin::Miter => Join::Miter,
            usvg::LineJoin::Round => Join::Round,
            usvg::LineJoin::Bevel => Join::Bevel,
            usvg::LineJoin::MiterClip => return Err(NeedsPixels),
        };
        let cap = match stroke.linecap() {
            usvg::LineCap::Butt => Cap::Butt,
            usvg::LineCap::Round => Cap::Round,
            usvg::LineCap::Square => Cap::Square,
        };
        let mut style = Stroke::new(stroke.width().get().into())
            .with_join(join)
            .with_caps(cap)
            .with_miter_limit(stroke.miterlimit().get().into());
        if let Some(dashes) = stroke.dasharray() {
            let dashes = dashes.iter().map(|length| f64::from(*length));
            style = style.with_dashes(stroke.dashoffset().into(), dashes);
        }
        let (brush, transform) = brush(stroke.paint(), stroke.opacity().get())?;
        let path = shape(path.data());
        if transform == Affine::IDENTITY {
            self.steps.push(Step::Stroke(path, style, brush));
        } else {
            let size = path.bounding_box().size().max_side() + style.width;
            let tolerance = (size / 10_000.0).max(1e-6);
            let outline = kurbo::stroke(path, &style, &StrokeOpts::default(), tolerance);
            self.push_fill(outline, Fill::NonZero, brush, transform);
        }
        Ok(())
    }

    fn path(&mut self, path: &usvg::Path) -> Result<(), NeedsPixels> {
        if !path.is_visible() {
            return Ok(());
        }
        match path.paint_order() {
            usvg::PaintOrder::FillAndStroke => {
                self.fill(path)?;
                self.stroke(path)
            }
            usvg::PaintOrder::StrokeAndFill => {
                self.stroke(path)?;
                self.fill(path)
            }
        }
    }

    /// Clips to one shape. Several shapes may overlap, which only pixels show right.
    fn clip(&mut self, clip: &usvg::ClipPath) -> Result<(), NeedsPixels> {
        if let Some(outer) = clip.clip_path() {
            self.clip(outer)?;
        }
        let mut transform = affine(clip.transform());
        let mut group = clip.root();
        loop {
            if group.clip_path().is_some() {
                return Err(NeedsPixels);
            }
            transform *= affine(group.transform());
            match group.children() {
                [] => {
                    self.steps.push(Step::Clip(Rect::ZERO.to_path(0.1)));
                    return Ok(());
                }
                [usvg::Node::Group(inner)] => group = inner,
                [usvg::Node::Path(path)] => {
                    let is_plain = path.is_visible()
                        && path
                            .fill()
                            .is_some_and(|fill| fill.rule() == usvg::FillRule::NonZero);
                    if !is_plain {
                        return Err(NeedsPixels);
                    }
                    self.steps.push(Step::Clip(transform * shape(path.data())));
                    return Ok(());
                }
                _ => return Err(NeedsPixels),
            }
        }
    }

    fn group(
        &mut self,
        group: &usvg::Group,
        parent: Transform,
        way: Option<&mut Vec<usize>>,
    ) -> Result<(), NeedsPixels> {
        if group.mask().is_some() || !group.filters().is_empty() {
            return Err(NeedsPixels);
        }
        self.steps.push(Step::Save(affine(group.transform())));
        if let Some(clip) = group.clip_path() {
            self.clip(clip)?;
        }
        if group.should_isolate() {
            let blend = blend(group.blend_mode());
            self.steps.push(Step::Layer(group.opacity().get(), blend));
        }
        let place = parent.pre_concat(group.transform());
        self.nodes(group, place, way)?;
        self.steps.push(Step::Restore);
        Ok(())
    }

    /// `way` is `None` inside of text, whose parts have no place in the tree.
    fn nodes(
        &mut self,
        group: &usvg::Group,
        place: Transform,
        mut way: Option<&mut Vec<usize>>,
    ) -> Result<(), NeedsPixels> {
        for (index, node) in group.children().iter().enumerate() {
            if let Some(way) = &mut way {
                way.push(index);
            }
            let before = self.steps.len();
            let result = match node {
                usvg::Node::Group(group) => self.group(group, place, way.as_deref_mut()),
                usvg::Node::Path(path) => self.path(path),
                usvg::Node::Text(text) => self.group(text.flattened(), place, None),
                usvg::Node::Image(_) => Err(NeedsPixels),
            };
            if result.is_err() {
                self.steps.truncate(before);
                match &way {
                    Some(way) => self.pixels(node, place, way),
                    None => return Err(NeedsPixels),
                }
            }
            if let Some(way) = &mut way {
                way.pop();
            }
        }
        Ok(())
    }

    fn pixels(&mut self, node: &usvg::Node, place: Transform, way: &[usize]) {
        let Some(area) = node.abs_layer_bounding_box() else {
            return;
        };
        let [left, top, right, bottom] =
            [area.left(), area.top(), area.right(), area.bottom()].map(f64::from);
        let area = Rect::new(left, top, right, bottom).intersect(self.view);
        if area.is_zero_area() || affine(place).determinant().abs() < 1e-12 {
            return;
        }
        let blend = match node {
            usvg::Node::Group(group) => blend(group.blend_mode()),
            _ => BlendMode::default(),
        };
        self.steps.push(Step::Save(affine(place).inverse()));
        if blend != BlendMode::default() {
            self.steps.push(Step::Layer(1.0, blend));
        }
        self.steps.push(Step::Pixels(Box::new(Part {
            way: way.to_vec(),
            place,
            area,
            pixels: Mutex::new(None),
        })));
        self.steps.push(Step::Restore);
    }
}

fn pixels(pixmap: Pixmap) -> Result<Image, GraphicsError> {
    let (width, height) = (pixmap.width(), pixmap.height());
    let alpha = ImageAlphaType::AlphaPremultiplied;
    Image::from_pixels(width, height, pixmap.take(), alpha)
}

impl Part {
    fn node<'a>(&self, tree: &'a usvg::Tree) -> Option<&'a usvg::Node> {
        let (last, groups) = self.way.split_last()?;
        let mut group = tree.root();
        for index in groups {
            match group.children().get(*index)? {
                usvg::Node::Group(inner) => group = inner,
                _ => return None,
            }
        }
        group.children().get(*last)
    }

    fn draw(&self, tree: &usvg::Tree, scale: f64, context: &mut dyn GraphicsContext) {
        let longest = self.area.size().max_side();
        let scale = scale.min(LONGEST_PART / longest);
        let side = |length: f64| (length * scale).ceil().max(1.0) as u32;
        let (width, height) = (side(self.area.width()), side(self.area.height()));
        let mut kept = self.pixels.lock().unwrap_or_else(PoisonError::into_inner);
        let is_fresh = kept
            .as_ref()
            .is_some_and(|image| (image.width(), image.height()) == (width, height));
        if !is_fresh {
            *kept = self.render(tree, width, height);
        }
        if let Some(image) = kept.as_ref() {
            context.image(image, self.area, 1.0);
        }
    }

    fn render(&self, tree: &usvg::Tree, width: u32, height: u32) -> Option<Image> {
        let node = self.node(tree)?;
        let bounds = node.abs_layer_bounding_box()?;
        let mut pixmap = Pixmap::new(width, height)?;
        let scale = Transform::from_scale(
            (f64::from(width) / self.area.width()) as f32,
            (f64::from(height) / self.area.height()) as f32,
        );
        let transform = scale
            .pre_translate(-self.area.x0 as f32, -self.area.y0 as f32)
            .pre_concat(self.place)
            .pre_translate(bounds.x(), bounds.y());
        resvg::render_node(node, transform, &mut pixmap.as_mut());
        pixels(pixmap).ok()
    }
}

fn fonts() -> Arc<fontdb::Database> {
    static FONTS: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut fonts = fontdb::Database::new();
        fonts.load_font_source(fontdb::Source::Binary(Arc::new(DEFAULT_FONT)));
        fonts.set_serif_family("Inter");
        fonts.set_sans_serif_family("Inter");
        fonts.set_cursive_family("Inter");
        fonts.set_fantasy_family("Inter");
        fonts.set_monospace_family("Inter");
        Arc::new(fonts)
    });
    fonts.clone()
}

/// Whether a picture inside of an SVG image has a sensible size.
fn is_small(kind: &usvg::ImageKind) -> bool {
    match kind {
        usvg::ImageKind::SVG(_) => true,
        usvg::ImageKind::JPEG(file)
        | usvg::ImageKind::PNG(file)
        | usvg::ImageKind::GIF(file)
        | usvg::ImageKind::WEBP(file) => imagesize::blob_size(file)
            .is_ok_and(|size| size.width as u64 * size.height as u64 <= MOST_PIXELS),
    }
}

fn links() -> usvg::ImageHrefResolver<'static> {
    let read = usvg::ImageHrefResolver::default_data_resolver();
    let depth = AtomicU32::new(0);
    usvg::ImageHrefResolver {
        resolve_data: Box::new(move |kind, data, options| {
            let is_deep = depth.fetch_add(1, Ordering::Relaxed) >= DEEPEST_IMAGES;
            let image = if is_deep {
                None
            } else {
                read(kind, data, options)
            };
            depth.fetch_sub(1, Ordering::Relaxed);
            image.filter(is_small)
        }),
        resolve_string: Box::new(|_, _| None),
    }
}

impl Svg {
    pub fn read(file: &[u8]) -> Result<Self, GraphicsError> {
        Self::read_with_fonts(file, [])
    }

    /// Like [`Svg::read`], with TTF, OTF or TTC files for its text.
    pub fn read_with_fonts(
        file: &[u8],
        files: impl IntoIterator<Item = Vec<u8>>,
    ) -> Result<Self, GraphicsError> {
        let mut fonts = fonts();
        for file in files {
            let source = fontdb::Source::Binary(Arc::new(file));
            let added = Arc::make_mut(&mut fonts).load_font_source(source);
            if added.is_empty() {
                return Err(GraphicsError::Font);
            }
        }
        let options = usvg::Options {
            font_family: "Inter".to_owned(),
            image_href_resolver: links(),
            fontdb: fonts,
            max_depth: DEEPEST,
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_data(file, &options)
            .map_err(|error| GraphicsError::Svg(error.to_string()))?;
        let size = tree.size();
        let mut builder = Builder {
            steps: Vec::new(),
            view: Rect::new(0.0, 0.0, size.width().into(), size.height().into()),
        };
        let root = tree.root();
        if builder
            .group(root, Transform::identity(), Some(&mut Vec::new()))
            .is_err()
        {
            return Err(GraphicsError::Svg(
                "its outermost group has effects".to_owned(),
            ));
        }
        let steps = builder.steps;
        Ok(Self(Arc::new(Parts { tree, steps })))
    }

    /// The size that the image asks for, in points.
    pub fn size(&self) -> Size {
        let size = self.0.tree.size();
        Size::new(size.width().into(), size.height().into())
    }

    /// How much the image grows to fit, and what it leaves free at the left and the top.
    fn fit(&self, width: f64, height: f64) -> (f64, Vec2) {
        let size = self.size();
        let scale = (width / size.width).min(height / size.height);
        let free = Size::new(width, height) - size * scale;
        (scale, free.to_vec2() / 2.0)
    }

    /// Draws the image on the processor. It keeps its proportions and sits in the middle.
    pub fn render(&self, width: u32, height: u32) -> Result<Image, GraphicsError> {
        if u64::from(width) * u64::from(height) > MOST_PIXELS {
            return Err(GraphicsError::Image);
        }
        let mut pixmap = Pixmap::new(width, height).ok_or(GraphicsError::Image)?;
        let (scale, free) = self.fit(width.into(), height.into());
        let transform = Transform::from_translate(free.x as f32, free.y as f32)
            .pre_scale(scale as f32, scale as f32);
        resvg::render(&self.0.tree, transform, &mut pixmap.as_mut());
        pixels(pixmap)
    }

    /// Draws the image as shapes, which stay sharp at every size. It keeps its proportions and sits
    /// in the middle of the rectangle.
    ///
    /// Filters, masks, patterns and pictures become pixels at the scale of the screen. They are
    /// kept until the size changes.
    pub fn draw(&self, context: &mut dyn GraphicsContext, to: Rect) {
        if !(to.is_finite() && to.width() > 0.0 && to.height() > 0.0) {
            return;
        }
        let (scale, free) = self.fit(to.width(), to.height());
        let place = to.origin().to_vec2() + free;
        context.save();
        context.transform(Affine::translate(place) * Affine::scale(scale));
        context.clip_rect(self.size().to_rect());
        for step in &self.0.steps {
            match step {
                Step::Save(transform) => {
                    context.save();
                    context.transform(*transform);
                }
                Step::Restore => context.restore(),
                Step::Clip(path) => context.clip(path),
                Step::Layer(opacity, blend) => context.layer(*opacity, *blend),
                Step::Fill(path, rule, brush) => context.fill(path, *rule, brush),
                Step::Stroke(path, stroke, brush) => context.stroke(path, stroke, brush),
                Step::Pixels(part) => {
                    let scale = scale * context.scale();
                    part.draw(&self.0.tree, scale, context);
                }
            }
        }
        context.restore();
    }
}

#[cfg(test)]
mod tests;
