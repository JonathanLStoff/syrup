use rapier2d::dynamics::{RigidBody, RigidBodyBuilder, RigidBodyType};
use rapier2d::math::{Rotation, Vector};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyKind {
    /// Never moves, like the ground.
    #[default]
    Fixed,
    /// Moves with the velocity you give it, and nothing can push it.
    Kinematic,
    /// Falls, collides and is pushed.
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyDef {
    pub kind: BodyKind,
    pub position: Vector,
    pub angle: f32,
    pub velocity: Vector,
    pub angular_velocity: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub gravity_scale: f32,
    pub fixed_rotation: bool,
    /// Checks the whole way of a fast body, so that it cannot jump through thin ones.
    pub bullet: bool,
    pub can_sleep: bool,
}

impl BodyDef {
    fn new(kind: BodyKind, position: Vector) -> Self {
        Self {
            kind,
            position,
            angle: 0.0,
            velocity: Vector::ZERO,
            angular_velocity: 0.0,
            linear_damping: 0.0,
            angular_damping: 0.0,
            gravity_scale: 1.0,
            fixed_rotation: false,
            bullet: false,
            can_sleep: true,
        }
    }

    pub fn fixed(position: Vector) -> Self {
        Self::new(BodyKind::Fixed, position)
    }

    pub fn kinematic(position: Vector) -> Self {
        Self::new(BodyKind::Kinematic, position)
    }

    pub fn dynamic(position: Vector) -> Self {
        Self::new(BodyKind::Dynamic, position)
    }

    pub(crate) fn build(&self) -> RigidBody {
        let kind = match self.kind {
            BodyKind::Fixed => RigidBodyType::Fixed,
            BodyKind::Kinematic => RigidBodyType::KinematicVelocityBased,
            BodyKind::Dynamic => RigidBodyType::Dynamic,
        };
        let mut body = RigidBodyBuilder::new(kind)
            .translation(self.position)
            .rotation(self.angle)
            .linvel(self.velocity)
            .angvel(self.angular_velocity)
            .linear_damping(self.linear_damping)
            .angular_damping(self.angular_damping)
            .gravity_scale(self.gravity_scale)
            .ccd_enabled(self.bullet)
            .can_sleep(self.can_sleep)
            .build();
        body.lock_rotations(self.fixed_rotation, false);
        body
    }
}

/// Reads a body.
#[derive(Clone, Copy, Debug)]
pub struct Body<'a>(pub(crate) &'a RigidBody);

impl Body<'_> {
    pub fn kind(&self) -> BodyKind {
        match self.0.body_type() {
            RigidBodyType::Dynamic => BodyKind::Dynamic,
            RigidBodyType::Fixed => BodyKind::Fixed,
            _ => BodyKind::Kinematic,
        }
    }

    pub fn position(&self) -> Vector {
        self.0.translation()
    }

    pub fn angle(&self) -> f32 {
        self.0.rotation().angle()
    }

    pub fn velocity(&self) -> Vector {
        self.0.linvel()
    }

    pub fn angular_velocity(&self) -> f32 {
        self.0.angvel()
    }

    pub fn mass(&self) -> f32 {
        self.0.mass()
    }

    pub fn is_awake(&self) -> bool {
        !self.0.is_sleeping()
    }

    /// `false` after a number that is not finite reached the body. It then stands still until
    /// [`BodyMut::set_enabled`].
    pub fn is_enabled(&self) -> bool {
        self.0.is_enabled()
    }

    /// From a point on the body to the same point in the world.
    pub fn to_world(&self, point: Vector) -> Vector {
        self.0.position().transform_point(point)
    }

    pub fn to_local(&self, point: Vector) -> Vector {
        self.0.position().inverse_transform_point(point)
    }
}

/// Changes a body and wakes it up.
#[derive(Debug)]
pub struct BodyMut<'a>(pub(crate) &'a mut RigidBody);

impl BodyMut<'_> {
    /// Jumps to a place, without touching anything on the way.
    pub fn set_position(&mut self, position: Vector, angle: f32) {
        self.0.set_translation(position, true);
        self.0.set_rotation(Rotation::new(angle), true);
    }

    pub fn set_velocity(&mut self, velocity: Vector) {
        self.0.set_linvel(velocity, true);
    }

    pub fn set_angular_velocity(&mut self, velocity: f32) {
        self.0.set_angvel(velocity, true);
    }

    /// Pushes the center in newtons during the next step.
    pub fn apply_force(&mut self, force: Vector) {
        self.0.add_force(force, true);
    }

    /// Pushes a point of the world during the next step.
    pub fn apply_force_at(&mut self, force: Vector, point: Vector) {
        self.0.add_force_at_point(force, point, true);
    }

    /// Turns the body during the next step.
    pub fn apply_torque(&mut self, torque: f32) {
        self.0.add_torque(torque, true);
    }

    /// Changes the velocity at once, like a hit.
    pub fn apply_impulse(&mut self, impulse: Vector) {
        self.0.apply_impulse(impulse, true);
    }

    pub fn apply_impulse_at(&mut self, impulse: Vector, point: Vector) {
        self.0.apply_impulse_at_point(impulse, point, true);
    }

    pub fn set_enabled(&mut self, is_enabled: bool) {
        self.0.set_enabled(is_enabled);
    }
}
