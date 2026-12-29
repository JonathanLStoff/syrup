use std::f32::consts::TAU;

use rapier2d::dynamics::{
    FixedJointBuilder, GenericJoint, GenericJointBuilder, JointAxesMask, JointAxis, MotorModel,
    PrismaticJointBuilder, RevoluteJointBuilder, RopeJointBuilder, SpringJointBuilder,
};
use rapier2d::math::{Pose, Vector};

/// A spring that swings `hertz` times per second. A `damping` of 1 stops it without a swing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub hertz: f32,
    pub damping: f32,
}

impl Spring {
    fn stiffness(self) -> f32 {
        (TAU * self.hertz).powi(2)
    }

    fn resistance(self) -> f32 {
        2.0 * self.damping * TAU * self.hertz
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motor {
    /// Radians or meters per second.
    pub speed: f32,
    /// The most torque or force that it uses.
    pub strength: f32,
}

/// How two bodies hold on to each other. Points and directions are those of the world at the
/// moment of [`World::create_joint`](crate::World::create_joint).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    /// Both bodies turn around one point, like a hinge.
    Revolute {
        anchor: Vector,
        /// The smallest and the largest angle between them, where 0 is the angle now.
        limits: Option<[f32; 2]>,
        motor: Option<Motor>,
    },
    /// The second body slides along a line, like a drawer.
    Prismatic {
        anchor: Vector,
        axis: Vector,
        limits: Option<[f32; 2]>,
        motor: Option<Motor>,
    },
    /// Keeps the distance between two points as it is now, like a rod or a spring.
    Distance {
        anchor_a: Vector,
        anchor_b: Vector,
        /// `None` is a stiff rod.
        spring: Option<Spring>,
    },
    /// Two points can come closer, but not further apart than `length`.
    Rope {
        anchor_a: Vector,
        anchor_b: Vector,
        length: f32,
    },
    /// Glues the bodies together.
    Weld { anchor: Vector },
    /// The second body is a wheel, which turns freely and moves on a spring along `axis`.
    Wheel {
        anchor: Vector,
        axis: Vector,
        spring: Spring,
        motor: Option<Motor>,
    },
}

/// A rod is a spring that is too fast to be seen.
const ROD: Spring = Spring {
    hertz: 60.0,
    damping: 1.0,
};

/// Makes a motor reach its speed within one step if its strength allows that.
const GRIP: f32 = 1e4;

impl Joint {
    pub(crate) fn is_valid(&self) -> bool {
        let points = |points: &[Vector]| points.iter().all(|point| point.is_finite());
        let is_axis = |axis: &Vector| axis.is_finite() && axis.length_squared() > 1e-12;
        let are_limits = |limits: &Option<[f32; 2]>| {
            limits.is_none_or(|[low, high]| low.is_finite() && high.is_finite() && low <= high)
        };
        let is_motor = |motor: &Option<Motor>| {
            motor.is_none_or(|motor| motor.speed.is_finite() && motor.strength >= 0.0)
        };
        let is_spring = |spring: &Spring| {
            spring.hertz.is_finite()
                && spring.hertz > 0.0
                && spring.damping.is_finite()
                && spring.damping >= 0.0
        };
        match self {
            Self::Revolute {
                anchor,
                limits,
                motor,
            } => points(&[*anchor]) && are_limits(limits) && is_motor(motor),
            Self::Prismatic {
                anchor,
                axis,
                limits,
                motor,
            } => points(&[*anchor]) && is_axis(axis) && are_limits(limits) && is_motor(motor),
            Self::Distance {
                anchor_a,
                anchor_b,
                spring,
            } => points(&[*anchor_a, *anchor_b]) && spring.as_ref().is_none_or(is_spring),
            Self::Rope {
                anchor_a,
                anchor_b,
                length,
            } => points(&[*anchor_a, *anchor_b]) && length.is_finite() && *length > 0.0,
            Self::Weld { anchor } => points(&[*anchor]),
            Self::Wheel {
                anchor,
                axis,
                spring,
                motor,
            } => points(&[*anchor]) && is_axis(axis) && is_spring(spring) && is_motor(motor),
        }
    }

    pub(crate) fn build(&self, a: &Pose, b: &Pose) -> GenericJoint {
        let in_a = |point: Vector| a.inverse_transform_point(point);
        let in_b = |point: Vector| b.inverse_transform_point(point);
        let angle = |axis: Vector| axis.y.atan2(axis.x);
        let frames = |anchor: Vector, turn: f32| {
            (
                Pose::new(in_a(anchor), turn - a.rotation.angle()),
                Pose::new(in_b(anchor), turn - b.rotation.angle()),
            )
        };
        let mut joint: GenericJoint = match *self {
            Self::Revolute { limits, motor, .. } => {
                let mut joint = RevoluteJointBuilder::new();
                if let Some(limits) = limits {
                    joint = joint.limits(limits);
                }
                if let Some(motor) = motor {
                    joint = joint
                        .motor_velocity(motor.speed, GRIP)
                        .motor_max_force(motor.strength);
                }
                joint.into()
            }
            Self::Prismatic {
                axis,
                limits,
                motor,
                ..
            } => {
                let mut joint = PrismaticJointBuilder::new(axis.normalize());
                if let Some(limits) = limits {
                    joint = joint.limits(limits);
                }
                if let Some(motor) = motor {
                    joint = joint
                        .motor_velocity(motor.speed, GRIP)
                        .motor_max_force(motor.strength);
                }
                joint.into()
            }
            Self::Distance {
                anchor_a,
                anchor_b,
                spring,
            } => {
                let spring = spring.unwrap_or(ROD);
                let length = anchor_a.distance(anchor_b);
                return SpringJointBuilder::new(length, spring.stiffness(), spring.resistance())
                    .spring_model(MotorModel::AccelerationBased)
                    .local_anchor1(in_a(anchor_a))
                    .local_anchor2(in_b(anchor_b))
                    .into();
            }
            Self::Rope {
                anchor_a,
                anchor_b,
                length,
            } => {
                return RopeJointBuilder::new(length)
                    .local_anchor1(in_a(anchor_a))
                    .local_anchor2(in_b(anchor_b))
                    .into();
            }
            Self::Weld { .. } => FixedJointBuilder::new().into(),
            Self::Wheel { spring, motor, .. } => {
                let mut joint = GenericJointBuilder::new(JointAxesMask::LIN_Y)
                    .motor_model(JointAxis::LinX, MotorModel::AccelerationBased)
                    .motor_position(
                        JointAxis::LinX,
                        0.0,
                        spring.stiffness(),
                        spring.resistance(),
                    );
                if let Some(motor) = motor {
                    joint = joint
                        .motor_velocity(JointAxis::AngX, motor.speed, GRIP)
                        .motor_max_force(JointAxis::AngX, motor.strength);
                }
                joint.into()
            }
        };
        let (anchor, turn) = match *self {
            Self::Prismatic { anchor, axis, .. } | Self::Wheel { anchor, axis, .. } => {
                (anchor, angle(axis))
            }
            Self::Revolute { anchor, .. } | Self::Weld { anchor } => (anchor, 0.0),
            Self::Distance { .. } | Self::Rope { .. } => return joint,
        };
        (joint.local_frame1, joint.local_frame2) = frames(anchor, turn);
        joint
    }
}

/// Pulls a body towards an anchor that follows the mouse.
pub(crate) fn mouse(grab: Vector, spring: Spring, strength: f32) -> GenericJoint {
    let mut joint = GenericJointBuilder::new(JointAxesMask::empty()).local_anchor2(grab);
    for axis in [JointAxis::LinX, JointAxis::LinY] {
        joint = joint
            .motor_model(axis, MotorModel::AccelerationBased)
            .motor_position(axis, 0.0, spring.stiffness(), spring.resistance())
            .motor_max_force(axis, strength);
    }
    joint.contacts_enabled(true).into()
}
