use std::time::{Duration, Instant};

use syrup_graphics::geometry::{Point, Rect, Size, Vec2};

use crate::{Component, Context, Event, Handle, Paint, PointerKind, Wheel};

const THICKNESS: f64 = 10.0;
const LEAST_THUMB: f64 = 24.0;

/// How long a finger may rest before it lifts and still flick, in seconds.
const REST: f64 = 0.08;
/// How long the content keeps moving after a flick, in seconds.
const GLIDE: f64 = 0.33;
/// The slowest movement after a flick, in points per second.
const SLOWEST: f64 = 25.0;

/// A finger that moves the content, which keeps moving for a while after a flick.
#[derive(Debug, Default)]
pub(super) struct Finger {
    last: Option<(Point, Instant)>,
    velocity: Vec2,
}

impl Finger {
    pub(super) fn down(&mut self, at: Point) {
        self.last = Some((at, Instant::now()));
        self.velocity = Vec2::ZERO;
    }

    pub(super) fn is_down(&self) -> bool {
        self.last.is_some()
    }

    /// Whether the finger or a flick moves the content.
    pub(super) fn is_moving(&self) -> bool {
        self.velocity.hypot() > 0.0
    }

    /// How far the finger moved.
    pub(super) fn moved(&mut self, at: Point) -> Vec2 {
        let now = Instant::now();
        let Some((from, before)) = self.last.replace((at, now)) else {
            return Vec2::ZERO;
        };
        let moved = at - from;
        let elapsed = (now - before).as_secs_f64().max(0.001);
        self.velocity = self
            .velocity
            .lerp(moved / elapsed, (elapsed / 0.03).min(1.0));
        moved
    }

    /// Returns whether the content keeps moving.
    pub(super) fn up(&mut self) -> bool {
        let rested = self.last.take().map(|(_, last)| last.elapsed());
        if rested.is_none_or(|rested| rested.as_secs_f64() > REST) {
            self.velocity = Vec2::ZERO;
        }
        self.velocity.hypot() > SLOWEST
    }

    pub(super) fn stop(&mut self) {
        *self = Self::default();
    }

    /// How far the content moves in a picture after a flick, or `None` once it stands still.
    pub(super) fn glide(&mut self, elapsed: Duration) -> Option<Vec2> {
        if self.is_down() || self.velocity.hypot() <= SLOWEST {
            return None;
        }
        let kept = (-elapsed.as_secs_f64() / GLIDE).exp();
        let moved = self.velocity * GLIDE * (1.0 - kept);
        self.velocity *= kept;
        Some(moved)
    }
}

/// One direction of scrolling and its bar.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bar {
    is_vertical: bool,
    offset: f64,
    content: f64,
    view: f64,
    /// Where on the thumb the pointer holds it.
    grabbed: Option<f64>,
}

impl Bar {
    pub(super) fn new(is_vertical: bool) -> Self {
        Self {
            is_vertical,
            offset: 0.0,
            content: 0.0,
            view: 0.0,
            grabbed: None,
        }
    }

    pub(super) fn offset(&self) -> f64 {
        self.offset
    }

    fn hidden(&self) -> f64 {
        (self.content - self.view).max(0.0)
    }

    pub(super) fn set_sizes(&mut self, content: f64, view: f64) {
        self.content = content;
        self.view = view;
        self.scroll_to(self.offset);
    }

    /// Returns whether anything moved.
    pub(super) fn scroll_to(&mut self, offset: f64) -> bool {
        let offset = offset.clamp(0.0, self.hidden());
        let has_moved = self.offset != offset;
        self.offset = offset;
        has_moved
    }

    /// Scrolls just far enough to show a part of the content.
    pub(super) fn reveal(&mut self, start: f64, end: f64) -> bool {
        let last = end - self.view;
        let offset = if start < self.offset || end - start > self.view {
            start
        } else {
            self.offset.max(last)
        };
        self.scroll_to(offset)
    }

    pub(super) fn is_held(&self) -> bool {
        self.grabbed.is_some()
    }

    fn along(&self, point: Point) -> f64 {
        if self.is_vertical { point.y } else { point.x }
    }

    /// The part of `area` that belongs to the bar.
    fn groove(&self, area: Rect) -> Rect {
        if self.is_vertical {
            Rect::new(area.x1 - THICKNESS, area.y0, area.x1, area.y1)
        } else {
            Rect::new(area.x0, area.y1 - THICKNESS, area.x1, area.y1)
        }
    }

    pub(super) fn is_over(&self, point: Point, area: Rect) -> bool {
        self.hidden() > 0.0 && self.groove(area).contains(point)
    }

    fn thumb(&self, area: Rect) -> Option<Rect> {
        if self.hidden() <= 0.0 || self.view <= 0.0 {
            return None;
        }
        let groove = self.groove(area);
        let origin = self.along(groove.origin());
        let length = if self.is_vertical {
            groove.height()
        } else {
            groove.width()
        };
        let thumb = (length * self.view / self.content).max(LEAST_THUMB.min(length));
        let start = origin + (length - thumb) * self.offset / self.hidden();
        Some(if self.is_vertical {
            Rect::new(groove.x0, start, groove.x1, start + thumb)
        } else {
            Rect::new(start, groove.y0, start + thumb, groove.y1)
        })
    }

    /// Takes hold of the bar if the pointer is on it.
    pub(super) fn grab(&mut self, point: Point, area: Rect) -> bool {
        let Some(thumb) = self.thumb(area) else {
            return false;
        };
        if !self.groove(area).contains(point) {
            return false;
        }
        let length =
            self.along(thumb.origin() + thumb.size().to_vec2()) - self.along(thumb.origin());
        let grabbed = if thumb.contains(point) {
            self.along(point) - self.along(thumb.origin())
        } else {
            length / 2.0
        };
        self.grabbed = Some(grabbed);
        self.drag(point, area);
        true
    }

    pub(super) fn drag(&mut self, point: Point, area: Rect) -> bool {
        let (Some(grabbed), Some(thumb)) = (self.grabbed, self.thumb(area)) else {
            return false;
        };
        let groove = self.groove(area);
        let size = |rect: Rect| {
            if self.is_vertical {
                rect.height()
            } else {
                rect.width()
            }
        };
        let room = (size(groove) - size(thumb)).max(1.0);
        let start = self.along(point) - grabbed - self.along(groove.origin());
        self.scroll_to(start / room * self.hidden())
    }

    pub(super) fn release(&mut self) {
        self.grabbed = None;
    }

    pub(super) fn paint(&self, paint: &mut Paint<'_>, area: Rect) {
        if let Some(thumb) = self.thumb(area) {
            let theme = paint.theme;
            theme.look.scroll_bar(paint, thumb, self.is_held());
        }
    }
}

pub(super) fn wheel_delta(wheel: &Wheel) -> Vec2 {
    if wheel.modifiers.contains(crate::Modifiers::SHIFT) && wheel.delta.x == 0.0 {
        Vec2::new(wheel.delta.y, 0.0)
    } else {
        wheel.delta
    }
}

type Add = Box<dyn FnOnce(&mut Context<'_>) -> crate::ComponentId>;

/// Shows a part of a larger component and scrolls it.
pub struct ScrollView {
    add: Option<Add>,
    content: Option<crate::ComponentId>,
    horizontal: Option<Bar>,
    vertical: Bar,
    finger: Finger,
    /// Whether the bars only show the place, because fingers move the content itself.
    is_touch: bool,
}

impl std::fmt::Debug for ScrollView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ScrollView")
            .field("offset", &self.offset())
            .finish_non_exhaustive()
    }
}

impl ScrollView {
    /// Scrolls up and down. The content is as wide as the view.
    pub fn vertical<T: Component>(content: T) -> Self {
        Self {
            add: Some(Box::new(move |context| context.add(content).id())),
            content: None,
            horizontal: None,
            vertical: Bar::new(true),
            finger: Finger::default(),
            is_touch: false,
        }
    }

    /// Scrolls in both directions.
    pub fn both<T: Component>(content: T) -> Self {
        Self {
            horizontal: Some(Bar::new(false)),
            ..Self::vertical(content)
        }
    }

    /// How much of the content is hidden on the left and at the top.
    pub fn offset(&self) -> Vec2 {
        let x = self.horizontal.map_or(0.0, |bar| bar.offset);
        Vec2::new(x, self.vertical.offset)
    }

    pub fn scroll_to(&mut self, offset: Vec2, context: &mut Context<'_>) {
        let across = self.horizontal.as_mut();
        let has_moved = across.is_some_and(|bar| bar.scroll_to(offset.x));
        if self.vertical.scroll_to(offset.y) || has_moved {
            self.place(context);
        }
    }

    /// Scrolls just far enough to show an area of the content.
    pub fn reveal(&mut self, area: Rect, context: &mut Context<'_>) {
        let across = self.horizontal.as_mut();
        let has_moved = across.is_some_and(|bar| bar.reveal(area.x0, area.x1));
        if self.vertical.reveal(area.y0, area.y1) || has_moved {
            self.place(context);
        }
    }

    fn place(&self, context: &mut Context<'_>) {
        if let Some(content) = self.content {
            let size = context.tree.bounds(content).size();
            let corner = (-self.offset()).to_point();
            let bounds = Rect::from_origin_size(corner, size);
            context.tree.set_bounds(content, bounds);
            context.repaint();
        }
    }
}

impl Component for ScrollView {
    fn attached(&mut self, context: &mut Context<'_>) {
        if let Some(add) = self.add.take() {
            self.content = Some(add(context));
        }
    }

    fn layout(&mut self, context: &mut Context<'_>) {
        let Some(content) = self.content else {
            return;
        };
        self.is_touch = context.theme().is_touch;
        let edge = if self.is_touch { 0.0 } else { THICKNESS };
        let view = context.size();
        let is_both = self.horizontal.is_some();
        let width = (!is_both).then_some(view.width);
        let mut wanted = context.tree.measure(content, width);
        if !is_both && wanted.height > view.height {
            wanted = context.tree.measure(content, Some(view.width - edge));
            wanted.width = view.width - edge;
        } else {
            wanted.width = if is_both {
                wanted.width.max(view.width)
            } else {
                view.width
            };
        }
        wanted.height = wanted.height.max(view.height);
        if let Some(bar) = &mut self.horizontal {
            bar.set_sizes(wanted.width, view.width);
        }
        self.vertical.set_sizes(wanted.height, view.height);
        let corner = (-self.offset()).to_point();
        let bounds = Rect::from_origin_size(corner, wanted);
        context.tree.set_bounds(content, bounds);
    }

    fn paint_over(&mut self, paint: &mut Paint<'_>) {
        if self.is_touch && !self.finger.is_moving() {
            return;
        }
        let area = paint.bounds();
        self.vertical.paint(paint, area);
        if let Some(bar) = &self.horizontal {
            bar.paint(paint, area);
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        let area = context.size().to_rect();
        match event {
            Event::Wheel(wheel) => {
                let before = self.offset();
                self.scroll_to(before - wheel_delta(wheel), context);
                self.offset() != before
            }
            Event::Down(pointer) if pointer.kind == PointerKind::Touch => {
                self.finger.down(pointer.position);
                context.set_animated(false);
                context.repaint();
                true
            }
            Event::Down(pointer) => {
                let across = self.horizontal.as_mut();
                if self.vertical.grab(pointer.position, area)
                    || across.is_some_and(|bar| bar.grab(pointer.position, area))
                {
                    self.place(context);
                    return true;
                }
                false
            }
            Event::Drag(pointer) => {
                if self.finger.is_down() {
                    let offset = self.offset() - self.finger.moved(pointer.position);
                    self.scroll_to(offset, context);
                    return true;
                }
                let across = self.horizontal.as_mut();
                let has_moved = across.is_some_and(|bar| bar.drag(pointer.position, area));
                if self.vertical.drag(pointer.position, area) || has_moved {
                    self.place(context);
                }
                true
            }
            Event::Frame(elapsed) => {
                let before = self.offset();
                if let Some(moved) = self.finger.glide(*elapsed) {
                    self.scroll_to(before - moved, context);
                }
                if *elapsed > Duration::ZERO && self.offset() == before {
                    self.finger.stop();
                    context.set_animated(false);
                    context.repaint();
                }
                true
            }
            Event::Up(_) | Event::Cancel => {
                if self.finger.is_down() {
                    if matches!(event, Event::Cancel) {
                        self.finger.stop();
                    }
                    let is_moving = self.finger.up();
                    context.set_animated(is_moving);
                    context.repaint();
                    return true;
                }
                self.vertical.release();
                if let Some(bar) = &mut self.horizontal {
                    bar.release();
                }
                context.repaint();
                true
            }
            _ => false,
        }
    }

    /// The bars are in front of the content, so the view takes the pointer there itself.
    fn covers(&self, point: Point, size: Size) -> bool {
        if self.is_touch {
            return false;
        }
        let area = size.to_rect();
        let bars = [Some(self.vertical), self.horizontal];
        bars.into_iter()
            .flatten()
            .any(|bar| bar.is_over(point, area))
    }
}

impl crate::Tree {
    /// Where a component is in one of the components around it.
    fn position_in(&self, id: crate::ComponentId, outer: crate::ComponentId) -> Rect {
        let corner = self.position(id) - self.position(outer);
        self.bounds(id).with_origin(corner.to_point())
    }

    /// Scrolls every view around a component, so that the component can be seen.
    pub fn reveal(&mut self, id: impl Into<crate::ComponentId>) {
        let id = id.into();
        let mut inner = id;
        let mut area = self.bounds(id);
        while let Some(outer) = self.parent(inner) {
            self.update(Handle::<ScrollView>::new(outer), |view, context| {
                view.reveal(area + view.offset(), context);
            });
            area = self.position_in(id, outer);
            area = area + self.bounds(outer).origin().to_vec2();
            inner = outer;
        }
    }
}
