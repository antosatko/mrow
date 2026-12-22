//! Falling over: what is rooted in the ground (trees, bushes, fences,
//! railings, poles, signs) tips about its base when knocked, faster the harder the blow,
//! and lies still where it meets the ground.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{PropKind, StandingProp, fixtures::Fixture};
use crate::{
    audio::{Sfx, SoundCue},
    layers::GameLayer,
};

/// Slowest and fastest a blow swings a prop, in radians per second.
const SWING: (f32, f32) = (0.8, 9.0);
/// How far a prop may swing where nothing stops it, as over a bridge's edge.
const FURTHEST: f32 = 2.6;
/// How far its hinge is kept above the ground.
const CLEARANCE: f32 = 0.04;

/// A prop tipping over, until it lands.
#[derive(Component, Debug)]
pub(super) struct Falling {
    kind: PropKind,
    /// How it stood.
    base: Vec3,
    upright: Quat,
    /// What it turns about, level or along its own length.
    axis: Vec3,
    angle: f32,
    swing: f32,
    shape: Shape,
    /// How far the ground is above its base, once looked for.
    sunk: Option<f32>,
    rebounded: bool,
}

/// What the ground stops of a prop.
#[derive(Clone, Copy, Debug)]
struct Shape {
    /// Its height.
    reach: f32,
    /// How far its middle lies above the ground once down.
    thick: f32,
    /// The angle its crown props its top up by.
    crown: f32,
    /// How fast each metre per second of a blow swings it.
    give: f32,
}

fn shape(prop: StandingProp) -> Option<Shape> {
    let scale = prop.scale.max(0.1);
    Some(match prop.kind {
        PropKind::Tree => Shape {
            reach: 5.5 * scale,
            thick: 0.18 * scale,
            crown: 0.08,
            give: 0.3 / scale,
        },
        PropKind::Bush => Shape {
            reach: 1.4 * scale,
            thick: 0.1 * scale,
            crown: 0.3,
            give: 0.4 / scale,
        },
        PropKind::Fence => Shape {
            reach: 1.2,
            thick: 0.1,
            crown: 0.0,
            give: 0.45,
        },
        PropKind::Rail => Shape {
            reach: 0.9,
            thick: 0.08,
            crown: 0.0,
            give: 0.4,
        },
        PropKind::Fixture(Fixture::Pole) => Shape {
            reach: 6.0,
            thick: 0.1,
            crown: 0.0,
            give: 0.22,
        },
        PropKind::Fixture(Fixture::CrossingSign) => Shape {
            reach: 3.3,
            thick: 0.12,
            crown: 0.0,
            give: 0.35,
        },
        PropKind::Fixture(Fixture::CrossingPost) => Shape {
            reach: 1.1,
            thick: 0.07,
            crown: 0.0,
            give: 0.5,
        },
        PropKind::Fixture(Fixture::StationLamp) => Shape {
            reach: 3.7,
            thick: 0.12,
            crown: 0.0,
            give: 0.3,
        },
        PropKind::Fixture(Fixture::StationFence) => Shape {
            reach: 1.1,
            thick: 0.06,
            crown: 0.0,
            give: 0.45,
        },
        PropKind::Fixture(Fixture::StationBoard) => Shape {
            reach: 2.3,
            thick: 0.08,
            crown: 0.0,
            give: 0.35,
        },
        PropKind::Fixture(Fixture::StreetLamp) => Shape {
            reach: 4.4,
            thick: 0.2,
            crown: 0.04,
            give: 0.28,
        },
        PropKind::Fixture(Fixture::Signpost) => Shape {
            reach: 3.0,
            thick: 0.12,
            crown: 0.0,
            give: 0.35,
        },
        PropKind::Fixture(Fixture::GardenFence | Fixture::ParkFence | Fixture::Hedge) => Shape {
            reach: 1.1,
            thick: 0.12,
            crown: 0.0,
            give: 0.45,
        },
        PropKind::Fixture(Fixture::Bollard | Fixture::PostBox) => Shape {
            reach: 1.0,
            thick: 0.14,
            crown: 0.0,
            give: 0.45,
        },
        _ => return None,
    })
}

impl Falling {
    /// How `prop`, standing at `place`, falls when a blow would send it off
    /// at `velocity`, or `None` if it is not rooted and tumbles away.
    pub(super) fn new(prop: StandingProp, place: &Transform, velocity: Vec3) -> Option<Self> {
        let mut shape = shape(prop)?;
        let push = velocity.with_y(0.0);
        // Something long can only fall across its length.
        let along = match prop.kind {
            PropKind::Fence
            | PropKind::Fixture(
                Fixture::StationFence
                | Fixture::StationBoard
                | Fixture::GardenFence
                | Fixture::ParkFence
                | Fixture::Hedge,
            ) => Some(place.rotation * Vec3::X),
            PropKind::Rail => Some(place.rotation * Vec3::Z),
            _ => None,
        };
        let axis = match along {
            Some(along) if along.cross(Vec3::Y).dot(push) < 0.0 => -along,
            Some(along) => along,
            None => Vec3::Y.cross(push).normalize_or(Vec3::X),
        };
        if prop.kind == PropKind::Fixture(Fixture::Pole) {
            // Falling sideways, it comes to rest on the end of its cross-arm.
            shape.crown = 0.1 * axis.cross(Vec3::Y).dot(place.rotation * Vec3::X).abs();
        }
        Some(Self {
            kind: prop.kind,
            base: place.translation,
            upright: place.rotation,
            axis,
            angle: 0.03,
            swing: (push.length() * shape.give).clamp(SWING.0, SWING.1),
            shape,
            sunk: None,
            rebounded: false,
        })
    }

    fn depth(&self) -> f32 {
        self.sunk.unwrap_or(0.0)
    }

    /// Where the prop is when tipped by `angle`.
    fn place(&self, angle: f32) -> (Vec3, Quat) {
        // It comes out of the ground as it goes down.
        let lift = (self.shape.thick + self.depth()) * angle.sin().max(0.0);
        (
            self.base + Vec3::Y * lift,
            Quat::from_axis_angle(self.axis, angle) * self.upright,
        )
    }

    /// Whether the ground is in the way when tipped by `angle`.
    fn blocked(&self, angle: f32, spatial: &SpatialQuery, ground: &SpatialQueryFilter) -> bool {
        let Shape {
            reach,
            thick,
            crown,
            ..
        } = self.shape;
        // Looking a little ahead, so on level ground it ends up level.
        let ahead = angle + (thick + CLEARANCE) / reach + crown;
        let lift = self.depth() + thick * angle.sin().max(0.0) + CLEARANCE;
        let origin = self.base + Vec3::Y * lift;
        Dir3::new(Quat::from_axis_angle(self.axis, ahead) * Vec3::Y)
            .is_ok_and(|way| spatial.cast_ray(origin, way, reach, true, ground).is_some())
    }
}

/// Swings falling props down under their own weight and stops them on
/// whatever solid thing they meet.
pub(super) fn fall(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut commands: Commands,
    mut props: Query<(Entity, &mut Falling, &mut Transform)>,
) {
    let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
    let dt = time.delta_secs().min(0.05);
    for (entity, mut falling, mut transform) in &mut props {
        if falling.sunk.is_none() {
            // Props on slopes are set a little into the ground.
            let above = falling.base + Vec3::Y;
            let depth = spatial
                .cast_ray(above, Dir3::NEG_Y, 1.0, true, &ground)
                // A hit at once means it starts inside something solid.
                .filter(|hit| hit.distance > 0.0)
                .map_or(0.0, |hit| 1.0 - hit.distance);
            falling.sunk = Some(depth);
        }
        // A rod's weight turning it about its end.
        let pull = 1.5 * 9.81 / falling.shape.reach * falling.angle.sin();
        falling.swing += pull * dt;
        let next = (falling.angle + falling.swing * dt).clamp(0.0, FURTHEST);
        let mut landed = next >= FURTHEST;
        if falling.swing > 0.0 && falling.blocked(next, &spatial, &ground) {
            // Close in on where it touches.
            let (mut free, mut stuck) = (falling.angle, next);
            for _ in 0..6 {
                let middle = free.midpoint(stuck);
                if falling.blocked(middle, &spatial, &ground) {
                    stuck = middle;
                } else {
                    free = middle;
                }
            }
            falling.angle = free;
            if falling.rebounded {
                landed = true;
            } else {
                // One small bounce takes the stiffness out of the stop.
                if matches!(
                    falling.kind,
                    PropKind::Tree | PropKind::Fixture(Fixture::Pole)
                ) {
                    commands.write_message(
                        SoundCue::at(Sfx::TreeFall, falling.base)
                            .gain((0.35 + 0.2 * falling.swing).min(1.0)),
                    );
                }
                falling.swing = -(falling.swing * 0.12).min(0.5);
                falling.rebounded = true;
            }
        } else {
            falling.angle = next;
        }
        (transform.translation, transform.rotation) = falling.place(falling.angle);
        if landed {
            commands.entity(entity).remove::<Falling>();
        }
    }
}
