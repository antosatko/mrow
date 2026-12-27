//! The ships' lights: lit portholes, lamps under the yards that show the
//! decks, red and green side lamps, and the big ships' searchlights, which
//! sweep the water. In the mist they glow and the beam shows
//! (`environment/mist.rs`), so a hull stands dark or lit against it.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Seeks, Ship};
use crate::{
    environment::{MistBeam, MistLamp},
    lamps::{Lamp, LampGlass, lamp_light},
    layers::GameLayer,
};

const WARM: Color = Color::srgb(1.0, 0.78, 0.5);
const COOL: Color = Color::srgb(0.93, 0.97, 1.0);
/// Lumens of the lamps under a yard, set for daylight like all lamps, and
/// how far from the camera they start to fade and are gone.
const FLOOD: f32 = 9.0e6;
const SEEN: (f32, f32) = (300.0, 400.0);
/// The searchlight: its lumens, how far it reaches, the half angle of its
/// beam, and how far it dips.
const BEAM: f32 = 1.4e9;
const REACH: f32 = 340.0;
const SPREAD: f32 = 0.055;
const DIP: f32 = 0.014;
/// How far to each side it sweeps, and in how many seconds there and back.
/// These go evenly into the hour after which the clock starts again.
const SWEEP: f32 = 0.6;
const EVERY: f32 = 30.0;
/// One that seeks something shines this much brighter, and reaches this much
/// past it, and turns so fast.
const SEEKING: f32 = 2.5;
const PAST: f32 = 1.35;
const FOLLOWS: f32 = 2.2;
/// How far ahead of the lens the beam is clear of the ship.
const CLEAR: f32 = 3.0;

/// Portholes of the Masaryk's sides: where along it, and the half breadth
/// there, as `tools/blender_masaryk.py` prints them.
const MASARYK_PORTS: [(f32, f32); 15] = [
    (-21.1, 0.714),
    (-19.1, 1.259),
    (-16.55, 1.86),
    (-15.55, 2.031),
    (-11.35, 2.536),
    (-10.35, 2.621),
    (-9.35, 2.694),
    (-8.35, 2.756),
    (3.85, 2.983),
    (9.85, 2.979),
    (10.85, 2.954),
    (11.85, 2.916),
    (16.55, 2.622),
    (17.55, 2.534),
    (20.65, 2.223),
];

/// The same for the monitor.
const MONITOR_PORTS: [(f32, f32); 18] = [
    (-20.1, 1.626),
    (-18.4, 2.035),
    (-15.9, 2.513),
    (-15.1, 2.616),
    (-12.6, 2.861),
    (-11.0, 2.916),
    (-10.2, 2.937),
    (-9.4, 2.954),
    (-6.2, 2.979),
    (1.0, 2.979),
    (3.6, 2.979),
    (6.2, 2.979),
    (7.0, 2.98),
    (10.6, 2.964),
    (11.5, 2.943),
    (16.4, 2.753),
    (17.2, 2.708),
    (21.6, 2.353),
];

#[derive(Clone, Copy)]
enum Look {
    Warm,
    White,
    Red,
    Green,
}

/// Bulbs: where, their look, and how strongly they glow in the mist, if at
/// all: only so many can (`environment/mist.rs`), so one of a pair does for both.
type Bulb = (Vec3, Look, f32);

const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// To the measures of `tools/blender_masaryk.py`: under the yard, on the
/// fronts of the bridge and the back of the after deckhouse, the masthead,
/// the side lamps, and the ensign's staff.
const MASARYK: [Bulb; 9] = [
    (at(-1.5, 8.95, -4.95), Look::Warm, 0.0),
    (at(1.5, 8.95, -4.95), Look::Warm, 1.6),
    (at(-0.6, 3.85, -9.85), Look::Warm, 0.0),
    (at(0.6, 3.85, -9.85), Look::Warm, 0.0),
    (at(0.0, 2.15, 9.25), Look::Warm, 0.6),
    (at(0.0, 11.9, -4.91), Look::White, 0.8),
    (at(-2.13, 4.36, -8.7), Look::Red, 0.6),
    (at(2.13, 4.36, -8.7), Look::Green, 0.6),
    (at(-0.45, 3.45, 24.02), Look::White, 0.4),
];

/// The same for `tools/blender_monitor.py`, with a yard and a masthead more.
const MONITOR: [Bulb; 11] = [
    (at(-1.5, 9.1, -5.74), Look::Warm, 0.0),
    (at(1.5, 9.1, -5.74), Look::Warm, 1.6),
    (at(-1.5, 8.6, 5.47), Look::Warm, 1.6),
    (at(1.5, 8.6, 5.47), Look::Warm, 0.0),
    (at(-0.8, 3.55, -11.2), Look::Warm, 0.0),
    (at(0.8, 3.55, -11.2), Look::Warm, 0.0),
    (at(0.0, 11.95, -5.66), Look::White, 0.8),
    (at(0.0, 11.45, 5.55), Look::White, 0.6),
    (at(-1.87, 4.12, -9.97), Look::Red, 0.6),
    (at(1.87, 4.12, -9.97), Look::Green, 0.6),
    (at(0.0, 4.1, 24.95), Look::White, 0.4),
];

/// The same for `tools/blender_omd.py`.
const OMD: [Bulb; 5] = [
    (at(-0.7, 7.95, 2.36), Look::Warm, 0.0),
    (at(0.7, 7.95, 2.36), Look::Warm, 1.2),
    (at(0.0, 8.95, 2.36), Look::White, 0.0),
    (at(-1.03, 3.2, 3.0), Look::Red, 0.4),
    (at(1.03, 3.2, 3.0), Look::Green, 0.4),
];

/// Meshes and glowing materials of the lights.
#[derive(Resource)]
pub(super) struct Lights {
    bulb: Handle<Mesh>,
    lens: Handle<Mesh>,
    /// The lit windows of the Masaryk, the monitor and a gunboat.
    windows: [Handle<Mesh>; 3],
    /// One for each `Look`, and the searchlight's.
    looks: [Handle<StandardMaterial>; 5],
}

/// A searchlight's mount: the way it sweeps about, from the bow, and where
/// in its sweep it began.
#[derive(Component)]
pub(super) struct Searchlight {
    home: f32,
    phase: f32,
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let round = |out: f32, y: f32, z: f32| {
        [-1.0, 1.0].map(|side| {
            Circle::new(0.1).mesh().build().transformed_by(
                Transform::from_xyz(side * out, y, z)
                    .with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)),
            )
        })
    };
    let square = |out: f32, y: f32, z: f32| {
        [-1.0, 1.0].map(|side| {
            Rectangle::new(0.44, 0.3).mesh().build().transformed_by(
                Transform::from_xyz(side * out, y, z)
                    .with_rotation(Quat::from_rotation_y(side * FRAC_PI_2)),
            )
        })
    };
    let masaryk = (MASARYK_PORTS.iter()).flat_map(|&(z, half)| round(half + 0.045, 0.78, z));
    let monitor = (MONITOR_PORTS.iter()).flat_map(|&(z, half)| round(half + 0.045, 0.98, z));
    let gunboat = ([-2.4, -1.2, 0.0, 1.2].into_iter())
        .flat_map(|z| round(1.405, 1.95, z))
        .chain(
            [(4.5, 1.33), (5.4, 1.27), (6.2, 1.22)]
                .into_iter()
                .flat_map(|(z, half)| square(half, 1.76, z)),
        );
    commands.insert_resource(Lights {
        bulb: meshes.add(Sphere::new(0.09).mesh().uv(12, 8)),
        lens: meshes.add(Circle::new(0.4)),
        windows: [
            meshes.add(joined(masaryk.collect())),
            meshes.add(joined(monitor.collect())),
            meshes.add(joined(gunboat.collect())),
        ],
        looks: std::array::from_fn(|_| {
            materials.add(StandardMaterial {
                base_color: Color::BLACK,
                ..default()
            })
        }),
    });
}

fn joined(parts: Vec<Mesh>) -> Mesh {
    let mut parts = parts.into_iter();
    let mut whole = parts.next().expect("a ship has windows");
    for part in parts {
        if let Err(error) = whole.merge(&part) {
            error!("Window meshes do not match: {error}");
        }
    }
    whole
}

fn glass(glow: LinearRgba) -> LampGlass {
    LampGlass {
        glow,
        overlay: false,
        always: true,
    }
}

impl Look {
    fn glow(self) -> LinearRgba {
        match self {
            Self::Warm => LinearRgba::rgb(6.0, 3.6, 1.6),
            Self::White => LinearRgba::rgb(6.0, 6.0, 5.6),
            Self::Red => LinearRgba::rgb(6.0, 0.3, 0.15),
            Self::Green => LinearRgba::rgb(0.2, 5.0, 1.2),
        }
    }
}

/// Hangs its lights on `look`, the model of `ship`.
pub(super) fn hang(commands: &mut Commands, lights: &Lights, look: Entity, ship: Ship) {
    let (bulbs, windows, floods): (&[Bulb], _, &[(Vec3, f32)]) = match ship {
        Ship::Masaryk => (
            &MASARYK,
            0,
            &[
                (at(0.0, 8.65, -4.4), 1.0),
                (at(0.0, 3.7, -10.7), 0.12),
                (at(0.0, 2.4, 9.8), 0.12),
            ],
        ),
        Ship::Monitor => (
            &MONITOR,
            1,
            &[
                (at(0.0, 8.8, -6.3), 1.0),
                (at(0.0, 8.3, 6.6), 1.0),
                (at(0.0, 3.9, -11.9), 0.12),
            ],
        ),
        Ship::Omd(_) => (&OMD, 2, &[(at(0.0, 7.7, 2.2), 0.7)]),
    };
    commands.spawn((
        Mesh3d(lights.windows[windows].clone()),
        MeshMaterial3d(lights.looks[Look::Warm as usize].clone()),
        glass(Look::Warm.glow()),
        ChildOf(look),
    ));
    for &(place, bulb, strength) in bulbs {
        let mut lamp = commands.spawn((
            Mesh3d(lights.bulb.clone()),
            MeshMaterial3d(lights.looks[bulb as usize].clone()),
            glass(bulb.glow()),
            Transform::from_translation(place),
            ChildOf(look),
        ));
        if strength > 0.0 {
            lamp.insert(MistLamp {
                tint: bulb.glow() * (1.0 / 6.0),
                strength,
            });
        }
    }
    for &(place, share) in floods {
        commands.spawn((
            lamp_light(
                Lamp {
                    lumens: FLOOD * share,
                    always: true,
                    reach: SEEN,
                },
                WARM,
                24.0,
            ),
            Transform::from_translation(place),
            ChildOf(look),
        ));
    }
}

impl Lights {
    /// The glowing glass of the searchlight on `mount`.
    pub(super) fn lens(&self, commands: &mut Commands, mount: Entity) -> Entity {
        commands
            .spawn((
                Mesh3d(self.lens.clone()),
                MeshMaterial3d(self.looks[4].clone()),
                glass(LinearRgba::rgb(14.0, 14.0, 13.0)),
                Transform::from_xyz(0.0, 0.88, -0.365).with_rotation(Quat::from_rotation_y(PI)),
                ChildOf(mount),
            ))
            .id()
    }
}

/// Lights the searchlight `mount`, which sweeps about `home`.
pub(super) fn light(commands: &mut Commands, lights: &Lights, mount: Entity, home: f32) {
    commands
        .entity(mount)
        .insert(Searchlight { home, phase: home });
    lights.lens(commands, mount);
    commands.spawn((
        SpotLight {
            color: COOL,
            intensity: BEAM,
            range: REACH,
            inner_angle: SPREAD * 0.5,
            outer_angle: SPREAD,
            ..default()
        },
        MistBeam {
            tint: COOL.to_linear(),
            spread: SPREAD,
            length: REACH,
        },
        Transform::from_xyz(0.0, 0.88, -0.45).with_rotation(Quat::from_rotation_x(-DIP)),
        Visibility::default(),
        ChildOf(mount),
    ));
}

/// Turns the searchlights, and ends their beams where they meet rock.
pub(super) fn sweep(
    time: Res<Time>,
    spatial: SpatialQuery,
    seekers: Query<&Seeks>,
    parents: Query<&ChildOf>,
    globals: Query<&GlobalTransform>,
    mut mounts: Query<(Entity, &Searchlight, &mut Transform)>,
    mut beams: Query<(&mut MistBeam, &mut SpotLight, &GlobalTransform, &ChildOf)>,
) {
    let now = time.elapsed_secs_wrapped();
    let sought =
        |mount: Entity| (parents.iter_ancestors(mount)).find_map(|above| seekers.get(above).ok());
    for (mount, searchlight, mut place) in &mut mounts {
        if let Some(Seeks(target)) = sought(mount)
            && let Ok(frame) = parents
                .get(mount)
                .and_then(|above| globals.get(above.parent()))
        {
            let to = frame.affine().inverse().transform_point3(*target) - place.translation;
            let turn = (-to.x).atan2(-to.z);
            let tilt = to.y.atan2(to.xz().length()) + DIP;
            let wanted = Quat::from_rotation_y(turn) * Quat::from_rotation_x(tilt);
            let share = 1.0 - (-FOLLOWS * time.delta_secs()).exp();
            place.rotation = place.rotation.slerp(wanted, share);
            continue;
        }
        let swing = (now * TAU / EVERY + searchlight.phase).sin();
        place.rotation = Quat::from_rotation_y(searchlight.home + SWEEP * swing);
    }
    let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
    for (mut beam, mut light, global, mount) in &mut beams {
        let reach = match sought(mount.parent()) {
            Some(Seeks(target)) => {
                light.intensity = BEAM * SEEKING;
                (global.translation().distance(*target) * PAST).max(REACH)
            }
            None => REACH,
        };
        if light.range != reach {
            light.range = reach;
        }
        let ahead = global.forward();
        let from = global.translation() + ahead * CLEAR;
        let length = spatial
            .cast_ray(from, ahead, reach - CLEAR, true, &ground)
            .map_or(reach, |hit| hit.distance + CLEAR);
        // Not at once, as it slides off an edge.
        let share = 1.0 - (-8.0 * time.delta_secs()).exp();
        beam.length += (length - beam.length) * share;
    }
}
