//! Collision rules for the car body's floor while the car is upright.
//! Driving on at least three wheels with suspension travel left, the
//! suspension carries the car, so ground contacts that only push up on the
//! floor (scrapes on ridges and bumps) are dropped. Otherwise, as when the
//! suspension bottoms out on a hard landing, floor contacts act as a slick
//! bump stop: they hold the body out of the ground with no friction or
//! bounce, so the car keeps its speed. Hits on the front, back, and sides,
//! and any contact while tipped over, collide as usual. A railing hit hard enough
//! to break is marked `Broken` and does not stop the car (`railings.rs`).

use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};

use super::{Car, CarTelemetry};
use crate::{
    railings::{Broken, RailCrash, Railing, breaks},
    terrain::{Smashed, Sturdy},
};

/// Wheels that must be on the ground for floor scrapes to be ignored.
const DRIVING_WHEELS: u8 = 3;
/// How upright the car must be (its up axis against world up).
const UPRIGHT: f32 = 0.6;
/// How closely a contact must push along the car's up axis to count as a
/// floor scrape.
const FLOOR_CONTACT: f32 = 0.7;

#[derive(SystemParam)]
pub struct CarContactHooks<'w, 's> {
    telemetry: Res<'w, CarTelemetry>,
    cars: Query<
        'w,
        's,
        (
            &'static Rotation,
            &'static LinearVelocity,
            &'static ComputedMass,
        ),
        With<Car>,
    >,
    railings: Query<'w, 's, (&'static GlobalTransform, Has<Broken>), With<Railing>>,
    sturdy: Query<'w, 's, &'static Sturdy>,
    smashed: Query<'w, 's, (), With<Smashed>>,
    broken: Query<'w, 's, (), (With<Railing>, With<Broken>)>,
    bodies: Query<'w, 's, &'static RigidBody>,
    crash: Res<'w, RailCrash>,
}

impl CollisionHooks for CarContactHooks<'_, '_> {
    fn modify_contacts(&self, contacts: &mut ContactPair, commands: &mut Commands) -> bool {
        // The manifold normal points from collider 1 to collider 2; flip it
        // so it is the push the car receives.
        let (car, sign, other) = if let Ok(car) = self.cars.get(contacts.collider1) {
            (car, -1.0, contacts.collider2)
        } else if let Ok(car) = self.cars.get(contacts.collider2) {
            (car, 1.0, contacts.collider1)
        } else {
            return true;
        };
        let (rotation, velocity, mass) = car;
        if let Ok((railing, broken)) = self.railings.get(other) {
            if broken {
                return false;
            }
            // The pair is checked a little before the surfaces meet.
            let met = contacts
                .manifolds
                .iter()
                .any(|manifold| !manifold.points.is_empty());
            // Lengths broken since the last frame are not in `crash` yet.
            let crash = self.crash.0 || !self.broken.is_empty();
            let normals = contacts.manifolds.iter().map(|manifold| manifold.normal);
            let hard = breaks(railing.rotation(), normals, velocity.0, mass.value(), crash);
            if met && hard {
                commands.entity(other).insert(Broken(velocity.0));
                return false;
            }
            return met;
        }
        let hit = if other == contacts.collider1 {
            contacts.body1
        } else {
            contacts.body2
        };
        let root = hit.unwrap_or(other);
        if self.smashed.contains(root) {
            return false;
        }
        if let Ok(sturdy) = self.sturdy.get(other) {
            let met = |manifold: &&ContactManifold| !manifold.points.is_empty();
            let speed = (contacts.manifolds.iter().filter(met))
                // Standing on it does not break it.
                .filter(|manifold| manifold.normal.y.abs() < FLOOR_CONTACT)
                .map(|manifold| manifold.normal.dot(velocity.0).abs())
                .fold(0.0, f32::max);
            if speed * mass.value() > sturdy.0 {
                commands.entity(root).insert(Smashed {
                    velocity: velocity.0,
                    mass: mass.value(),
                });
                return false;
            }
        }
        // Another car under this one is no ground to skim over.
        let loose = [contacts.body1, contacts.body2]
            .into_iter()
            .flatten()
            .all(|body| self.bodies.get(body).is_ok_and(RigidBody::is_dynamic));
        if loose {
            return true;
        }
        let up = rotation.0 * Vec3::Y;
        if up.y < UPRIGHT {
            return true;
        }
        let is_floor =
            |manifold: &ContactManifold| (manifold.normal * sign).dot(up) >= FLOOR_CONTACT;
        let carried = self.telemetry.grounded_wheels >= DRIVING_WHEELS && !self.telemetry.bottomed;
        if carried {
            contacts.manifolds.retain(|manifold| !is_floor(manifold));
        } else {
            for manifold in &mut contacts.manifolds {
                if is_floor(manifold) {
                    manifold.friction = 0.0;
                    manifold.restitution = 0.0;
                }
            }
        }
        !contacts.manifolds.is_empty()
    }
}
