//! The points levers beside the tracks in the race with a train behind
//! (`race/chase.rs`). One that the car rams throws the points under the
//! train, which jolts over them and loses speed: longer, the harder the lever
//! was to get at. The last one throws it off the line.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{Race, RacePart, RacePhase, chase};
use crate::{
    audio::{Sfx, SoundCue},
    camera::CameraShake,
    car::Car,
    particles::{self, Burst as _},
    terrain::{Line, TRACK_SIDE},
};

/// How near the car must come, and how fast (m/s).
const TOUCH: f32 = 2.5;
const LEAST: f32 = 6.0;
/// Seconds the train is slowed for: by a lever between the tracks, by one
/// beyond the track where trains come, and by one right behind a coach.
const SLOWED: [f32; 3] = [1.3, 2.0, 2.8];
/// How far past a coach each of these stands, and how far left of the middle
/// between the tracks.
const PAST: [f32; 3] = [105.0, 70.0, 27.0];
const LEFT: [f32; 3] = [0.0, -TRACK_SIDE - 2.2, TRACK_SIDE + 0.4];
/// How far before the end the last one stands.
const LAST: f32 = 200.0;
/// How far one that is thrown leans over, in radians.
const THROWN: f32 = 1.15;

#[derive(Component)]
pub(super) struct Lever {
    /// Metres along the line.
    pub along: f32,
    /// Seconds it slows the train, or `None` for the last.
    pub slows: Option<f32>,
    pub thrown: bool,
    /// The train has been over its points.
    pub spent: bool,
    way: Vec3,
}

#[derive(Resource)]
pub(super) struct LeverLook {
    post: Handle<Mesh>,
    disc: Handle<Mesh>,
    lamp: Handle<Mesh>,
    iron: Handle<StandardMaterial>,
    paint: Handle<StandardMaterial>,
    waits: Handle<StandardMaterial>,
    done: Handle<StandardMaterial>,
}

/// The lamp of one, which turns green once it is thrown.
#[derive(Component)]
pub(super) struct LeverLamp(Entity);

pub(super) fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |color: Color, glow: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: color,
            emissive: glow,
            perceptual_roughness: 0.6,
            ..default()
        })
    };
    commands.insert_resource(LeverLook {
        post: meshes.add(Cuboid::new(0.16, 2.3, 0.16)),
        disc: meshes.add(Cylinder::new(0.55, 0.06)),
        lamp: meshes.add(Sphere::new(0.2)),
        iron: paint(Color::srgb(0.12, 0.12, 0.13), LinearRgba::BLACK),
        paint: paint(Color::srgb(0.95, 0.72, 0.08), LinearRgba::BLACK),
        waits: paint(Color::srgb(1.0, 0.3, 0.1), LinearRgba::rgb(9.0, 1.1, 0.1)),
        done: paint(Color::srgb(0.2, 1.0, 0.3), LinearRgba::rgb(0.3, 7.0, 1.0)),
    });
}

/// Sets them out by the coaches at `places` along `line`.
pub(super) fn lay_out(commands: &mut Commands, look: &LeverLook, line: &Line, places: &[f32]) {
    let last = line.length() - LAST;
    let along_coaches = (places.iter().enumerate())
        .map(|(number, along)| {
            let kind = number % SLOWED.len();
            (along + PAST[kind], LEFT[kind], Some(SLOWED[kind]))
        })
        .filter(|(along, ..)| *along < last - 60.0);
    for (along, aside, slows) in along_coaches.chain([(last, 0.0, None)]) {
        let at = line.at(along);
        let way = (line.at(along + 4.0) - at).normalize_or(Vec3::NEG_Z);
        let left = Vec3::Y.cross(way).normalize_or_zero();
        let size = if slows.is_none() { 1.5 } else { 1.0 };
        let lever = commands
            .spawn((
                Name::new("Points lever"),
                Lever {
                    along,
                    slows,
                    thrown: false,
                    spent: false,
                    way,
                },
                RacePart,
                DespawnOnExit::<AppState>(AppState::InGame),
                Transform::from_translation(at + left * aside)
                    .looking_to(way, Vec3::Y)
                    .with_scale(Vec3::splat(size)),
                Visibility::default(),
            ))
            .id();
        let part = |mesh: &Handle<Mesh>, paint: &Handle<StandardMaterial>, place: Transform| {
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                place,
                ChildOf(lever),
            )
        };
        commands.spawn(part(
            &look.post,
            &look.iron,
            Transform::from_xyz(0.0, 1.15, 0.0),
        ));
        commands.spawn(part(
            &look.disc,
            &look.paint,
            Transform::from_xyz(0.0, 1.7, 0.0)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ));
        commands.spawn((
            part(&look.lamp, &look.waits, Transform::from_xyz(0.0, 2.45, 0.0)),
            LeverLamp(lever),
        ));
    }
}

/// Throws those the car rams.
pub(super) fn ram(
    mut commands: Commands,
    race: Res<Race>,
    look: Res<LeverLook>,
    mut shake: ResMut<CameraShake>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut levers: Query<(Entity, &mut Lever, &mut Transform), Without<Car>>,
    mut lamps: Query<(&LeverLamp, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if race.phase != RacePhase::Running {
        return;
    }
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    for (entity, mut lever, mut place) in &mut levers {
        let near = place.translation.distance(car.translation) < TOUCH + 0.5 * place.scale.x;
        if lever.thrown || !near || velocity.length() < LEAST {
            continue;
        }
        lever.thrown = true;
        let at = place.translation + Vec3::Y;
        place.rotate_axis(
            Dir3::new(lever.way.cross(Vec3::Y)).unwrap_or(Dir3::X),
            -THROWN,
        );
        for (lamp, mut paint) in &mut lamps {
            if lamp.0 == entity {
                paint.0 = look.done.clone();
            }
        }
        shake.add(0.25);
        commands.write_message(SoundCue::at(Sfx::HitMetal, at));
        commands.write_message(SoundCue::flat(Sfx::Checkpoint).gain(0.7));
        let push = velocity.0 * 0.3;
        commands.burst(move |p| particles::metal_sparks(p, at, push, 1.6));
    }
}

/// What the points do to a train whose front is `front` metres along `line`.
pub(super) fn jolt(
    commands: &mut Commands,
    line: &Line,
    front: f32,
    levers: &mut Query<&mut Lever>,
) -> Option<chase::Jolt> {
    let mut found = None;
    for mut lever in levers {
        if lever.spent || front < lever.along {
            continue;
        }
        lever.spent = true;
        if !lever.thrown {
            continue;
        }
        let at = line.at(lever.along) + Vec3::Y;
        let left = Vec3::Y.cross(lever.way);
        commands.write_message(SoundCue::at(Sfx::TrainWhistle, at));
        commands.write_message(SoundCue::at(Sfx::Crash, at));
        for side in [-0.8, 0.8] {
            let from = at + left * (TRACK_SIDE + side);
            let push = lever.way * 14.0;
            commands.burst(move |p| particles::metal_sparks(p, from, push, 3.0));
        }
        found = Some(match lever.slows {
            Some(seconds) => chase::Jolt::Slowed(seconds),
            None => chase::Jolt::Derailed,
        });
    }
    found
}
