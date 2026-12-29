//! 2D physics for interfaces and games, with the words of Box2D: worlds, bodies, fixtures and
//! joints. The engine is Rapier, so there is no C++ to build, and results differ from Box2D.
//!
//! Units are meters, kilograms and seconds, and angles are in radians. Bodies work best between
//! 0.1 and 10 meters, so scale the drawing and not the world.
//!
//! ```
//! use syrup_box2d::{BodyDef, ContactEvent, FixtureDef, Shape, Vec2, World};
//!
//! let mut world = World::new(Vec2::new(0.0, -10.0));
//! let ground = world.create_body(&BodyDef::fixed(Vec2::ZERO));
//! world.create_fixture(ground, &Shape::rectangle(20.0, 1.0), &FixtureDef::default())?;
//! let ball = world.create_body(&BodyDef::dynamic(Vec2::new(0.0, 4.0)));
//! world.create_fixture(ball, &Shape::circle(0.5), &FixtureDef::default())?;
//!
//! let mut landed = false;
//! for _ in 0..120 {
//!     world.step(1.0 / 60.0);
//!     landed |= world.events().iter().any(|event| matches!(event, ContactEvent::Began { .. }));
//! }
//! assert!(landed);
//! assert!((world.body(ball).unwrap().position().y - 1.0).abs() < 0.02);
//! # Ok::<(), syrup_box2d::PhysicsError>(())
//! ```
#![forbid(unsafe_code)]

mod body;
mod contact;
#[cfg(feature = "draw")]
mod draw;
mod fixture;
mod joint;
mod world;

pub use body::{Body, BodyDef, BodyKind, BodyMut};
pub use contact::ContactEvent;
#[cfg(feature = "draw")]
pub use draw::{DebugDraw, draw};
pub use fixture::{FixtureDef, Shape};
pub use joint::{Joint, Motor, Spring};
pub use rapier2d::math::Vector as Vec2;
pub use world::{BodyId, FixtureId, JointId, PhysicsError, RayHit, World};
