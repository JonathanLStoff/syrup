use std::collections::HashMap;

use rapier2d::dynamics::{ImpulseJointHandle, RigidBodyHandle};
use rapier2d::geometry::{Aabb, ColliderHandle, Cuboid, Ray};
use rapier2d::math::{Pose, Vector};
use rapier2d::pipeline::{PhysicsWorld, QueryFilter};

use crate::body::{Body, BodyDef, BodyMut};
use crate::contact::{Collector, ContactEvent, Filter, Hooks};
use crate::fixture::{FixtureDef, Shape};
use crate::joint::{Joint, Spring, mouse};

/// The step of [`World::advance`].
const STEP: f32 = 1.0 / 60.0;
/// After a longer pause the world slows down instead of catching up.
const MOST_STEPS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyId(pub(crate) RigidBodyHandle);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FixtureId(pub(crate) ColliderHandle);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JointId(pub(crate) ImpulseJointHandle);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicsError {
    /// A size is zero, negative or not finite, or the points of a polygon lie on one line.
    Shape,
    /// A number is not finite or negative where it must not be.
    Number,
    /// The body does not exist any more, or a joint got the same one twice.
    Body,
}

impl std::fmt::Display for PhysicsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Shape => "the shape has no valid size",
            Self::Number => "a number is out of range",
            Self::Body => "the body does not exist or is the same one twice",
        })
    }
}

impl std::error::Error for PhysicsError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub fixture: FixtureId,
    pub point: Vector,
    /// Points away from the surface.
    pub normal: Vector,
    /// How far along the ray, from 0 at the start to 1 at the end.
    pub fraction: f32,
}

/// Everything that moves and collides.
pub struct World {
    pub(crate) inner: PhysicsWorld,
    collector: Collector,
    events: Vec<ContactEvent>,
    filter: Option<Filter>,
    /// The hidden bodies that [`World::grab`] pulls towards.
    mice: HashMap<JointId, BodyId>,
    left_over: f32,
}

impl std::fmt::Debug for World {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("World")
            .field("gravity", &self.inner.gravity)
            .field("bodies", &self.inner.bodies.len())
            .field("fixtures", &self.inner.colliders.len())
            .finish_non_exhaustive()
    }
}

impl World {
    /// Gravity is in meters per second squared, such as `(0.0, -9.8)` where up is positive.
    pub fn new(gravity: Vector) -> Self {
        let mut inner = PhysicsWorld::new();
        inner.gravity = gravity;
        Self {
            inner,
            collector: Collector::default(),
            events: Vec::new(),
            filter: None,
            mice: HashMap::new(),
            left_over: 0.0,
        }
    }

    pub fn set_gravity(&mut self, gravity: Vector) {
        self.inner.gravity = gravity;
        self.inner.wake_up_all(true);
    }

    /// Decides for each pair of fixtures that comes close whether they may touch, after their
    /// categories and groups allowed it.
    pub fn set_filter(
        &mut self,
        filter: impl Fn(FixtureId, FixtureId) -> bool + Send + Sync + 'static,
    ) {
        self.filter = Some(Box::new(filter));
    }

    pub fn create_body(&mut self, body: &BodyDef) -> BodyId {
        BodyId(self.inner.insert_body(body.build()))
    }

    /// Removes a body with its fixtures and joints.
    pub fn destroy_body(&mut self, body: BodyId) {
        let mice: Vec<_> = self
            .inner
            .impulse_joints_with(body.0)
            .map(|(_, _, joint, _)| JointId(joint))
            .filter_map(|joint| self.mice.remove(&joint))
            .collect();
        for body in mice.into_iter().chain([body]) {
            self.inner.remove_body(body.0);
        }
    }

    pub fn create_fixture(
        &mut self,
        body: BodyId,
        shape: &Shape,
        fixture: &FixtureDef,
    ) -> Result<FixtureId, PhysicsError> {
        let fixture = fixture.build(shape)?;
        if !self.inner.bodies.contains(body.0) {
            return Err(PhysicsError::Body);
        }
        Ok(FixtureId(self.inner.insert_collider(fixture, Some(body.0))))
    }

    pub fn destroy_fixture(&mut self, fixture: FixtureId) {
        self.inner.remove_collider(fixture.0);
    }

    /// The body that a fixture belongs to.
    pub fn owner(&self, fixture: FixtureId) -> Option<BodyId> {
        let fixture = self.inner.colliders.get(fixture.0)?;
        fixture.parent().map(BodyId)
    }

    pub fn body(&self, body: BodyId) -> Option<Body<'_>> {
        self.inner.bodies.get(body.0).map(Body)
    }

    pub fn body_mut(&mut self, body: BodyId) -> Option<BodyMut<'_>> {
        self.inner.bodies.get_mut(body.0).map(BodyMut)
    }

    pub fn bodies(&self) -> impl Iterator<Item = (BodyId, Body<'_>)> {
        self.inner
            .rigid_bodies()
            .map(|(id, body)| (BodyId(id), Body(body)))
            .filter(|(id, _)| !self.mice.values().any(|mouse| mouse == id))
    }

    /// `do_collide` says whether the two bodies still touch each other.
    pub fn create_joint(
        &mut self,
        a: BodyId,
        b: BodyId,
        joint: &Joint,
        do_collide: bool,
    ) -> Result<JointId, PhysicsError> {
        if !joint.is_valid() {
            return Err(PhysicsError::Number);
        }
        let pose = |body: BodyId| self.inner.bodies.get(body.0).map(|body| *body.position());
        let (Some(pose_a), Some(pose_b), true) = (pose(a), pose(b), a != b) else {
            return Err(PhysicsError::Body);
        };
        let mut joint = joint.build(&pose_a, &pose_b);
        joint.contacts_enabled = do_collide;
        Ok(JointId(self.inner.insert_impulse_joint(a.0, b.0, joint)))
    }

    pub fn destroy_joint(&mut self, joint: JointId) {
        self.inner.remove_impulse_joint(joint.0);
        if let Some(mouse) = self.mice.remove(&joint) {
            self.inner.remove_body(mouse.0);
        }
    }

    /// Takes hold of a body at a point of the world, as a mouse does. Move it with
    /// [`World::drag`], and let go with [`World::destroy_joint`].
    ///
    /// `strength` is the most force in newtons. A thousand times the mass of the body is a good
    /// start.
    pub fn grab(
        &mut self,
        body: BodyId,
        point: Vector,
        strength: f32,
    ) -> Result<JointId, PhysicsError> {
        if !point.is_finite() || !strength.is_finite() || strength <= 0.0 {
            return Err(PhysicsError::Number);
        }
        let held = self
            .inner
            .bodies
            .get_mut(body.0)
            .ok_or(PhysicsError::Body)?;
        held.wake_up(true);
        let spring = Spring {
            hertz: 5.0,
            damping: 0.7,
        };
        let joint = mouse(
            held.position().inverse_transform_point(point),
            spring,
            strength,
        );
        let anchor = self.create_body(&BodyDef::fixed(point));
        let joint = JointId(self.inner.insert_impulse_joint(anchor.0, body.0, joint));
        self.mice.insert(joint, anchor);
        Ok(joint)
    }

    /// Moves the point that a grabbed body is pulled to.
    pub fn drag(&mut self, joint: JointId, point: Vector) {
        let Some(anchor) = self.mice.get(&joint).filter(|_| point.is_finite()) else {
            return;
        };
        if let Some(anchor) = self.inner.bodies.get_mut(anchor.0) {
            anchor.set_translation(point, true);
        }
        let held = self
            .inner
            .impulse_joints
            .get(joint.0)
            .map(|joint| joint.body2());
        if let Some(held) = held.and_then(|held| self.inner.bodies.get_mut(held)) {
            held.wake_up(true);
        }
    }

    fn step_once(&mut self, seconds: f32) {
        self.inner.integration_parameters.dt = seconds;
        self.inner
            .step_with_events(&Hooks(self.filter.as_ref()), &self.collector);
        if let Ok(events) = self.collector.0.get_mut() {
            self.events.append(events);
        }
        for (_, body) in self.inner.bodies.iter_mut() {
            body.reset_forces(false);
            body.reset_torques(false);
        }
    }

    /// Moves the world on. Use the same time for every step, such as a 60th of a second, or let
    /// [`World::advance`] do that.
    pub fn step(&mut self, seconds: f32) {
        self.events.clear();
        if seconds.is_finite() && seconds > 0.0 {
            self.step_once(seconds);
        }
    }

    /// Moves the world on by the time since the last picture, in steps of a 60th of a second.
    pub fn advance(&mut self, seconds: f32) {
        self.events.clear();
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        self.left_over = (self.left_over + seconds).min(STEP * MOST_STEPS as f32);
        while self.left_over >= STEP {
            self.left_over -= STEP;
            self.step_once(STEP);
        }
    }

    /// What happened during the last [`World::step`] or [`World::advance`].
    pub fn events(&self) -> &[ContactEvent] {
        &self.events
    }

    /// The first fixture on the way between two points. Queries see the world as it was after the
    /// last step. Sensors do not count.
    pub fn cast_ray(&self, from: Vector, to: Vector) -> Option<RayHit> {
        if !from.is_finite() || !to.is_finite() || from == to {
            return None;
        }
        let ray = Ray::new(from, to - from);
        let filter = QueryFilter::default().exclude_sensors();
        let (fixture, hit) = self
            .inner
            .cast_ray_and_get_normal(&ray, 1.0, true, filter)?;
        Some(RayHit {
            fixture: FixtureId(fixture),
            point: ray.point_at(hit.time_of_impact),
            normal: hit.normal,
            fraction: hit.time_of_impact,
        })
    }

    /// The fixtures at a point, for example under the mouse.
    pub fn at_point(&self, point: Vector) -> Vec<FixtureId> {
        if !point.is_finite() {
            return Vec::new();
        }
        self.inner
            .intersect_point(point, QueryFilter::default())
            .map(|(fixture, _)| FixtureId(fixture))
            .collect()
    }

    /// The fixtures that touch a rectangle between two corners.
    pub fn in_rectangle(&self, corner: Vector, opposite: Vector) -> Vec<FixtureId> {
        if !corner.is_finite() || !opposite.is_finite() {
            return Vec::new();
        }
        let area = Aabb::new(corner.min(opposite), corner.max(opposite));
        let shape = Cuboid::new(area.half_extents());
        let place = Pose::new(area.center(), 0.0);
        self.inner
            .intersect_shape(place, &shape, QueryFilter::default())
            .map(|(fixture, _)| FixtureId(fixture))
            .collect()
    }
}
