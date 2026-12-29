use rapier2d::geometry::TypedShape;
use rapier2d::math::{Pose, Vector};
use syrup_graphics::geometry::{Affine, BezPath, Circle, Point, Shape as _, Stroke};
use syrup_graphics::{Brush, Color, Fill, GraphicsContext};

use crate::World;

/// How [`draw`] shows a world.
#[derive(Clone, Copy, Debug)]
pub struct DebugDraw {
    /// From the world to the canvas. [`DebugDraw::new`] puts the origin at a point of the canvas,
    /// with up as the positive direction.
    pub view: Affine,
    pub awake: Color,
    pub asleep: Color,
    pub fixed: Color,
    pub sensor: Color,
    pub joint: Color,
    pub contact: Color,
}

impl DebugDraw {
    pub fn new(origin: Point, points_per_meter: f64) -> Self {
        Self {
            view: Affine::new([
                points_per_meter,
                0.0,
                0.0,
                -points_per_meter,
                origin.x,
                origin.y,
            ]),
            awake: Color::from_rgb8(230, 150, 140),
            asleep: Color::from_rgb8(140, 140, 150),
            fixed: Color::from_rgb8(120, 200, 120),
            sensor: Color::from_rgb8(220, 200, 90),
            joint: Color::from_rgb8(110, 190, 210),
            contact: Color::from_rgb8(240, 80, 80),
        }
    }
}

fn point(place: &Pose, at: Vector) -> Point {
    let at = place.transform_point(at);
    Point::new(at.x.into(), at.y.into())
}

fn lines(points: impl Iterator<Item = Point>, is_closed: bool) -> BezPath {
    let mut path = BezPath::new();
    for (index, point) in points.enumerate() {
        if index == 0 {
            path.move_to(point);
        } else {
            path.line_to(point);
        }
    }
    if is_closed && !path.is_empty() {
        path.close_path();
    }
    path
}

fn outline(shape: TypedShape<'_>, place: &Pose) -> (BezPath, bool) {
    match shape {
        TypedShape::Ball(ball) => {
            let center = point(place, Vector::ZERO);
            let mut path = Circle::new(center, ball.radius.into()).to_path(0.01);
            path.move_to(center);
            path.line_to(point(place, Vector::new(ball.radius, 0.0)));
            (path, true)
        }
        TypedShape::Cuboid(cuboid) => {
            let half = cuboid.half_extents;
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            let corners = corners.map(|(x, y)| point(place, Vector::new(x * half.x, y * half.y)));
            (lines(corners.into_iter(), true), true)
        }
        TypedShape::Capsule(capsule) => {
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            let along = (b - a).normalize_or(Vector::X);
            let start = along.to_angle();
            let steps = 12;
            let end = |center: Vector, from: f32| {
                (0..=steps).map(move |step| {
                    let angle = from + std::f32::consts::PI * step as f32 / steps as f32;
                    center + Vector::from_angle(angle) * capsule.radius
                })
            };
            let quarter = std::f32::consts::FRAC_PI_2;
            let round = end(b, start - quarter).chain(end(a, start + quarter));
            (lines(round.map(|at| point(place, at)), true), true)
        }
        TypedShape::ConvexPolygon(polygon) => {
            let corners = polygon.points().iter().map(|at| point(place, *at));
            (lines(corners, true), true)
        }
        TypedShape::Polyline(chain) => {
            let corners = chain.vertices().iter().map(|at| point(place, *at));
            (lines(corners, false), false)
        }
        _ => (BezPath::new(), false),
    }
}

/// Draws the outlines of all fixtures, the joints and the points where fixtures touch.
pub fn draw(world: &World, canvas: &mut dyn GraphicsContext, style: &DebugDraw) {
    let line = Stroke::new(1.0);
    for (_, fixture) in world.inner.all_colliders() {
        let body = fixture
            .parent()
            .and_then(|body| world.inner.bodies.get(body));
        let color = match body {
            _ if fixture.is_sensor() => style.sensor,
            Some(body) if !body.is_dynamic_or_kinematic() => style.fixed,
            Some(body) if body.is_sleeping() || !body.is_enabled() => style.asleep,
            _ => style.awake,
        };
        let (path, is_filled) = outline(fixture.shape().as_typed_shape(), fixture.position());
        let path = style.view * path;
        if is_filled {
            canvas.fill(&path, Fill::NonZero, &Brush::Color(color.with_alpha(0.3)));
        }
        canvas.stroke(&path, &line, &Brush::Color(color));
    }
    for (_, joint) in world.inner.impulse_joints() {
        let bodies = (
            world.inner.bodies.get(joint.body1()),
            world.inner.bodies.get(joint.body2()),
        );
        let (Some(a), Some(b)) = bodies else {
            continue;
        };
        let corners = [
            point(a.position(), Vector::ZERO),
            point(a.position(), joint.data.local_anchor1()),
            point(b.position(), joint.data.local_anchor2()),
            point(b.position(), Vector::ZERO),
        ];
        let path = style.view * lines(corners.into_iter(), false);
        canvas.stroke(&path, &line, &Brush::Color(style.joint));
    }
    for pair in world.inner.contact_pairs() {
        if !pair.has_any_active_contact() {
            continue;
        }
        let Some(first) = world.inner.colliders.get(pair.collider1) else {
            continue;
        };
        let contacts = pair.manifolds().iter().flat_map(|part| &part.points);
        for contact in contacts.filter(|contact| contact.dist <= 0.01) {
            let at = style.view * point(first.position(), contact.local_p1);
            let dot = Circle::new(at, 2.5).to_path(0.1);
            canvas.fill(&dot, Fill::NonZero, &Brush::Color(style.contact));
        }
    }
}
