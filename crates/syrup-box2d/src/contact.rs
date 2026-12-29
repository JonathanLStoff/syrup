use std::sync::Mutex;

use rapier2d::dynamics::{RigidBodySet, SoftBodySet, SoftBodyTearEvent};
use rapier2d::geometry::{ColliderSet, CollisionEvent, ContactPair, SolverFlags};
use rapier2d::math::{Real, Vector};
use rapier2d::pipeline::{EventHandler, PairFilterContext, PhysicsHooks};

use crate::FixtureId;
use crate::fixture::may_touch;

/// What happened between two fixtures during a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ContactEvent {
    /// Two fixtures began to touch, or something entered a sensor.
    Began { a: FixtureId, b: FixtureId },
    /// They let go, or one of them was removed.
    Ended { a: FixtureId, b: FixtureId },
    /// A contact was stronger than [`FixtureDef::report_force`](crate::FixtureDef::report_force).
    /// It comes with every step in which that is so.
    Hit {
        a: FixtureId,
        b: FixtureId,
        /// In newtons.
        force: f32,
        /// Where they touch in the world.
        point: Vector,
        /// The direction from `a` to `b`.
        normal: Vector,
    },
}

#[derive(Default)]
pub(crate) struct Collector(pub(crate) Mutex<Vec<ContactEvent>>);

impl Collector {
    fn push(&self, event: ContactEvent) {
        if let Ok(mut events) = self.0.lock() {
            events.push(event);
        }
    }
}

impl EventHandler for Collector {
    fn handle_collision_event(
        &self,
        _bodies: &RigidBodySet,
        _colliders: &ColliderSet,
        event: CollisionEvent,
        _pair: Option<&ContactPair>,
    ) {
        let (a, b) = (FixtureId(event.collider1()), FixtureId(event.collider2()));
        self.push(if event.started() {
            ContactEvent::Began { a, b }
        } else {
            ContactEvent::Ended { a, b }
        });
    }

    fn handle_contact_force_event(
        &self,
        _dt: Real,
        _bodies: &RigidBodySet,
        colliders: &ColliderSet,
        pair: &ContactPair,
        force: Real,
    ) {
        let Some((manifold, contact)) = pair.find_deepest_contact() else {
            return;
        };
        let Some(first) = colliders.get(pair.collider1) else {
            return;
        };
        self.push(ContactEvent::Hit {
            a: FixtureId(pair.collider1),
            b: FixtureId(pair.collider2),
            force,
            point: first.position().transform_point(contact.local_p1),
            normal: manifold.data.normal,
        });
    }

    fn handle_soft_body_tear_event(&self, _bodies: &SoftBodySet, _event: &SoftBodyTearEvent) {}
}

pub(crate) type Filter = Box<dyn Fn(FixtureId, FixtureId) -> bool + Send + Sync>;

pub(crate) struct Hooks<'a>(pub(crate) Option<&'a Filter>);

impl Hooks<'_> {
    fn allows(&self, pair: &PairFilterContext<'_>) -> bool {
        let bits = |handle| pair.colliders.get(handle).map(|fixture| fixture.user_data);
        let (Some(a), Some(b)) = (bits(pair.collider1), bits(pair.collider2)) else {
            return false;
        };
        let ids = (FixtureId(pair.collider1), FixtureId(pair.collider2));
        may_touch(a, b) && self.0.is_none_or(|filter| filter(ids.0, ids.1))
    }
}

impl PhysicsHooks for Hooks<'_> {
    fn filter_contact_pair(&self, pair: &PairFilterContext<'_>) -> Option<SolverFlags> {
        self.allows(pair)
            .then_some(SolverFlags::COMPUTE_RIGID_IMPULSES)
    }

    fn filter_intersection_pair(&self, pair: &PairFilterContext<'_>) -> bool {
        self.allows(pair)
    }
}
