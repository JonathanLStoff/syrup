use rapier2d::dynamics::CoefficientCombineRule;
use rapier2d::geometry::{ActiveCollisionTypes, Collider, ColliderBuilder};
use rapier2d::math::{Pose, Vector};
use rapier2d::pipeline::{ActiveEvents, ActiveHooks};

use crate::PhysicsError;

/// A shape around the origin of its body. Move it with [`Shape::at`].
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    form: Form,
    center: Vector,
    angle: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Form {
    Circle(f32),
    Capsule(Vector, Vector, f32),
    Rectangle(f32, f32),
    Polygon(Vec<Vector>),
    Chain(Vec<Vector>, bool),
}

impl Shape {
    fn new(form: Form) -> Self {
        Self {
            form,
            center: Vector::ZERO,
            angle: 0.0,
        }
    }

    pub fn circle(radius: f32) -> Self {
        Self::new(Form::Circle(radius))
    }

    /// A line with round ends.
    pub fn capsule(from: Vector, to: Vector, radius: f32) -> Self {
        Self::new(Form::Capsule(from, to, radius))
    }

    /// The whole width and height, not half of them as in Box2D.
    pub fn rectangle(width: f32, height: f32) -> Self {
        Self::new(Form::Rectangle(width, height))
    }

    /// The smallest polygon without dents around all points.
    pub fn polygon(points: impl Into<Vec<Vector>>) -> Self {
        Self::new(Form::Polygon(points.into()))
    }

    /// Lines without mass, for the ground.
    pub fn chain(points: impl Into<Vec<Vector>>) -> Self {
        Self::new(Form::Chain(points.into(), false))
    }

    /// Lines that end where they began.
    pub fn closed_chain(points: impl Into<Vec<Vector>>) -> Self {
        Self::new(Form::Chain(points.into(), true))
    }

    /// Moves and turns the shape on its body.
    pub fn at(mut self, center: Vector, angle: f32) -> Self {
        self.center = center;
        self.angle = angle;
        self
    }

    fn builder(&self) -> Option<ColliderBuilder> {
        let is_size = |size: f32| size.is_finite() && size > 0.0;
        let are_points = |points: &[Vector]| points.iter().all(|point| point.is_finite());
        if !are_points(&[self.center]) || !self.angle.is_finite() {
            return None;
        }
        let builder = match &self.form {
            Form::Circle(radius) if is_size(*radius) => ColliderBuilder::ball(*radius),
            Form::Capsule(from, to, radius) if is_size(*radius) && are_points(&[*from, *to]) => {
                ColliderBuilder::capsule_from_endpoints(*from, *to, *radius)
            }
            Form::Rectangle(width, height) if is_size(*width) && is_size(*height) => {
                ColliderBuilder::cuboid(width / 2.0, height / 2.0)
            }
            Form::Polygon(points) if are_points(points) && has_area(points) => {
                ColliderBuilder::convex_hull(points)?
            }
            Form::Chain(points, is_closed)
                if are_points(points) && points.len() >= if *is_closed { 3 } else { 2 } =>
            {
                let mut points = points.clone();
                if *is_closed {
                    points.push(points[0]);
                }
                ColliderBuilder::polyline(points, None)
            }
            _ => return None,
        };
        Some(builder.position(Pose::new(self.center, self.angle)))
    }
}

/// Points on one line have no hull.
fn has_area(points: &[Vector]) -> bool {
    let Some(first) = points.first() else {
        return false;
    };
    let far = points
        .iter()
        .map(|point| *point - *first)
        .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .unwrap_or_default();
    let width = points
        .iter()
        .map(|point| (*point - *first).perp_dot(far).abs())
        .fold(0.0, f32::max);
    width > far.length_squared() * 1e-5
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FixtureDef {
    /// Kilograms for each square meter.
    pub density: f32,
    pub friction: f32,
    /// How much of the speed is left after a bounce, from 0 to 1.
    pub restitution: f32,
    /// Reports what touches it, but nothing bounces off.
    pub is_sensor: bool,
    /// What the fixture is, as bits.
    pub category: u32,
    /// The categories that it touches.
    pub mask: u32,
    /// Fixtures with the same number always touch if it is positive and never if it is negative,
    /// whatever their categories are.
    pub group: i32,
    /// Reports [`ContactEvent::Hit`](crate::ContactEvent::Hit) when the contact is stronger than
    /// this many newtons.
    pub report_force: Option<f32>,
}

impl Default for FixtureDef {
    fn default() -> Self {
        Self {
            density: 1.0,
            friction: 0.6,
            restitution: 0.0,
            is_sensor: false,
            category: 1,
            mask: u32::MAX,
            group: 0,
            report_force: None,
        }
    }
}

impl FixtureDef {
    pub(crate) fn build(&self, shape: &Shape) -> Result<Collider, PhysicsError> {
        let is_amount = |amount: f32| amount.is_finite() && amount >= 0.0;
        if ![self.density, self.friction, self.restitution]
            .into_iter()
            .chain(self.report_force)
            .all(is_amount)
        {
            return Err(PhysicsError::Number);
        }
        let mut events = ActiveEvents::COLLISION_EVENTS;
        events.set(
            ActiveEvents::CONTACT_FORCE_EVENTS,
            self.report_force.is_some(),
        );
        let builder = shape.builder().ok_or(PhysicsError::Shape)?;
        Ok(builder
            .density(self.density)
            .friction(self.friction)
            .friction_combine_rule(CoefficientCombineRule::GeometricMean)
            .restitution(self.restitution)
            .restitution_combine_rule(CoefficientCombineRule::Max)
            .sensor(self.is_sensor)
            .active_events(events)
            .active_collision_types(
                ActiveCollisionTypes::default() | ActiveCollisionTypes::KINEMATIC_FIXED,
            )
            .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS | ActiveHooks::FILTER_INTERSECTION_PAIR)
            .contact_force_event_threshold(self.report_force.unwrap_or(f32::MAX))
            .user_data(self.filter_bits())
            .build())
    }

    fn filter_bits(&self) -> u128 {
        u128::from(self.category)
            | u128::from(self.mask) << 32
            | u128::from(self.group as u32) << 64
    }
}

/// The rule of Box2D for two fixtures, from their stored bits.
pub(crate) fn may_touch(a: u128, b: u128) -> bool {
    let part = |bits: u128, index: u32| (bits >> (32 * index)) as u32;
    let group = part(a, 2) as i32;
    if group != 0 && group == part(b, 2) as i32 {
        return group > 0;
    }
    part(a, 0) & part(b, 1) != 0 && part(b, 0) & part(a, 1) != 0
}
