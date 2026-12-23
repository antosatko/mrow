//! What a ship is to cars and shots: a plain hull, and on it a box or drum
//! for each thing worth aiming at, each its own collider that says which part
//! of the ship it is. `tune hitboxes 1` on the console draws them.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::Ship;
use crate::{layers::GameLayer, tuning::tune};

/// A part of a ship that is hit on its own. The collider's entity has this,
/// and `ColliderOf` leads from it to the ship.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShipPart {
    Hull,
    /// The conning tower and bridge, or a gunboat's wheelhouse.
    Bridge,
    Searchlight,
    /// Funnels, and the engine room under them.
    Engine,
    /// A gun turret, or the open gun of a gunboat.
    Turret(End),
    MachineGun(End),
    /// The mines on the stern, on one side.
    Mines(Side),
    Cabin,
    /// Deckhouses of no use to anyone.
    Deckhouse,
    /// The boat a ship sends out, and the mine it may carry.
    Raft,
    Mine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Fore,
    Aft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Port,
    Starboard,
}

#[derive(Component, Clone, Copy, Debug)]
pub(super) enum Shape {
    Box(Vec3),
    /// Radius and height.
    Drum(f32, f32),
}

use End::{Aft, Fore};
use Shape::{Box, Drum};
use ShipPart::*;
use Side::{Port, Starboard};

type Hitbox = (ShipPart, Vec3, Shape);

const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Middles and sizes, to the measures of `tools/blender_masaryk.py`.
const MASARYK: [Hitbox; 11] = [
    (Turret(Fore), at(0.0, 2.0, -13.25), Drum(1.3, 1.65)),
    (Turret(Aft), at(0.0, 2.0, 13.55), Drum(1.3, 1.65)),
    (MachineGun(Fore), at(0.0, 2.28, -10.75), Drum(0.7, 2.2)),
    (MachineGun(Aft), at(0.0, 2.97, 7.75), Drum(0.7, 1.82)),
    (Bridge, at(0.0, 3.23, -8.5), Box(at(3.0, 4.1, 3.7))),
    (Searchlight, at(0.0, 6.1, -8.0), Drum(0.6, 1.2)),
    (Engine, at(0.0, 3.05, -1.97), Box(at(2.7, 3.75, 1.3))),
    (Deckhouse, at(0.0, 2.25, -5.75), Box(at(2.3, 2.15, 1.8))),
    (Deckhouse, at(0.0, 1.56, -0.85), Box(at(3.6, 0.76, 4.2))),
    (Deckhouse, at(0.0, 1.47, 4.55), Box(at(1.7, 0.58, 3.0))),
    (Deckhouse, at(0.0, 1.62, 7.75), Box(at(2.4, 0.88, 2.8))),
];

/// The same for `tools/blender_monitor.py`.
const MONITOR: [Hitbox; 11] = [
    (Turret(Fore), at(0.0, 2.35, -14.5), Drum(1.45, 1.95)),
    (Turret(Aft), at(0.0, 2.35, 14.3), Drum(1.45, 1.95)),
    (MachineGun(Fore), at(0.0, 2.4, -12.0), Drum(0.8, 2.0)),
    (MachineGun(Aft), at(0.0, 3.0, 7.5), Drum(0.8, 1.7)),
    (Bridge, at(0.0, 3.3, -9.0), Box(at(3.7, 3.8, 4.2))),
    (Searchlight, at(0.0, 5.4, -9.0), Drum(0.6, 1.0)),
    (Engine, at(0.0, 3.6, -3.2), Box(at(3.0, 4.6, 2.0))),
    (Deckhouse, at(0.0, 2.1, -1.8), Box(at(3.0, 1.5, 7.0))),
    (Deckhouse, at(0.0, 1.8, 7.2), Box(at(2.5, 0.8, 4.0))),
    (Mines(Port), at(-1.55, 1.95, 21.2), Box(at(0.75, 1.15, 6.4))),
    (
        Mines(Starboard),
        at(1.55, 1.95, 21.2),
        Box(at(0.75, 1.15, 6.4)),
    ),
];

/// The same for `tools/blender_omd.py`.
const OMD: [Hitbox; 7] = [
    (Turret(Fore), at(0.0, 2.0, -7.3), Drum(0.6, 1.8)),
    (Turret(Aft), at(0.0, 1.6, 8.8), Drum(0.6, 1.8)),
    (MachineGun(Fore), at(0.0, 3.2, -1.9), Drum(0.35, 1.2)),
    (MachineGun(Aft), at(0.0, 2.85, 4.4), Drum(0.35, 1.2)),
    (Bridge, at(0.0, 2.9, 1.6), Box(at(1.8, 3.4, 2.8))),
    (Cabin, at(0.0, 1.85, -2.6), Box(at(2.9, 1.6, 7.0))),
    (Engine, at(0.0, 1.7, 5.0), Box(at(2.2, 1.3, 3.8))),
];

impl Ship {
    fn hitboxes(self) -> &'static [Hitbox] {
        match self {
            Self::Masaryk => &MASARYK,
            Self::Monitor => &MONITOR,
            Self::Omd(_) => &OMD,
        }
    }

    /// The hull up to the deck: half breadths along the ship from the bow,
    /// then the heights of deck and keel.
    fn hull(self) -> Collider {
        let (lines, deck, keel): (&[(f32, f32)], f32, f32) = match self {
            Self::Masaryk => (
                &[
                    (-23.75, 0.1),
                    (-16.55, 1.95),
                    (-8.95, 2.75),
                    (0.25, 3.0),
                    (9.25, 3.0),
                    (21.05, 2.22),
                    (23.75, 1.85),
                ],
                1.18,
                -1.0,
            ),
            Self::Monitor => (
                &[
                    (-25.0, 0.1),
                    (-16.0, 2.6),
                    (-7.0, 3.0),
                    (9.0, 3.0),
                    (25.0, 2.05),
                ],
                1.41,
                -1.0,
            ),
            Self::Omd(_) => (
                &[
                    (-10.5, 0.1),
                    (-7.0, 1.3),
                    (-2.0, 2.0),
                    (5.0, 2.0),
                    (10.5, 1.3),
                ],
                1.2,
                -0.9,
            ),
        };
        let corners: Vec<Vec3> = (lines.iter())
            .flat_map(|&(z, half)| [-half, half].map(|x| (x, z)))
            .flat_map(|(x, z)| [at(x, deck, z), at(x * 0.9, keel, z)])
            .collect();
        Collider::convex_hull(&corners).expect("a hull has breadth, length and depth")
    }
}

/// Gives the ship's body `hull` its shapes.
pub(super) fn fit(commands: &mut Commands, hull: Entity, ship: Ship) {
    commands
        .entity(hull)
        .insert((RigidBody::Static, ship.hull(), Hull, layers()));
    for &(part, middle, shape) in ship.hitboxes() {
        add(commands, hull, part, middle, shape);
    }
}

/// Gives `body`, a ship or a boat, one more shape.
pub(super) fn add(
    commands: &mut Commands,
    body: Entity,
    part: ShipPart,
    middle: Vec3,
    shape: Shape,
) -> Entity {
    let collider = match shape {
        Box(size) => Collider::cuboid(size.x, size.y, size.z),
        Drum(radius, height) => Collider::cylinder(radius, height),
    };
    commands
        .spawn((
            Name::new(format!("{part:?}")),
            part,
            shape,
            collider,
            layers(),
            Transform::from_translation(middle),
            ChildOf(body),
        ))
        .id()
}

/// Ground to drive on, and also something shots look for.
fn layers() -> CollisionLayers {
    CollisionLayers::new([GameLayer::Ground, GameLayer::Prop], LayerMask::ALL)
}

/// Draws the hitboxes, with those worth aiming at in red.
pub(super) fn show(mut gizmos: Gizmos, parts: Query<(&ShipPart, &Shape, &GlobalTransform)>) {
    if tune("hitboxes", 0.0) < 0.5 {
        return;
    }
    for (part, shape, global) in &parts {
        let color = match part {
            Hull | Cabin | Deckhouse | Raft => Color::srgb(0.3, 0.8, 1.0),
            _ => Color::srgb(1.0, 0.25, 0.1),
        };
        let place = global.compute_transform();
        match *shape {
            Box(size) => gizmos.cube(place.with_scale(size), color),
            Drum(radius, height) => {
                let cylinder = Cylinder::new(radius, height);
                gizmos.primitive_3d(&cylinder, place.to_isometry(), color);
            }
        }
    }
}
