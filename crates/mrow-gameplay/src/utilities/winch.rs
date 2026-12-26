//! The ghost's hook (`Utility::Winch`): while its key is held, a hook flies
//! where the player aims, bites into the ground, a prop or a raider's car,
//! and is reeled in. That pulls the car up a slope, or a raider to it.

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use super::{Utility, UtilitySlots};
use crate::{
    assets::{model_mesh, model_paint},
    audio::{Drone, Sfx, SoundCue},
    camera::{CameraShake, GameplayCamera},
    car::{AiCar, Car},
    layers::GameLayer,
    particles::{self, Burst as _},
    ships::hanging_line,
    vehicle::VehicleBuild,
};

const HOOK: &str = "weapons/grapnel.glb";
/// How far it reaches (m), and how fast it flies and is reeled in (m/s).
pub(crate) const REACH: f32 = 48.0;
const FLIES: f32 = 95.0;
const REELS: f32 = 11.0;
/// How hard it pulls: up to so many m/s², this fast to answer.
const PULLS: f32 = 19.0;
const ANSWERS: f32 = 5.0;
/// Share of that a car that is dragged feels, and the share left for the
/// player's own.
const DRAGS: f32 = 1.5;
const RECOILS: f32 = 0.25;
/// So near it stops pulling (m).
const SHORT: f32 = 3.2;

/// What the hook is in.
#[derive(Clone, Copy, Debug)]
enum Hold {
    Nothing,
    Ground,
    /// A body, at this point of it.
    Body(Entity, Vec3),
}

#[derive(Clone, Copy, Debug)]
struct Line {
    /// Where the hook is, or will bite.
    end: Vec3,
    hold: Hold,
    /// How far it has flown, and has to.
    flown: f32,
    far: f32,
}

#[derive(Resource, Debug, Default)]
pub(crate) struct Winch {
    line: Option<Line>,
    /// It has let go and must be used anew.
    spent: bool,
}

impl Winch {
    /// Whether it is in something and pulls.
    pub(crate) fn pulls(&self) -> bool {
        (self.line)
            .is_some_and(|line| line.flown >= line.far && !matches!(line.hold, Hold::Nothing))
    }
}

#[derive(Component)]
pub(super) enum WinchPart {
    Rope,
    Hook,
    Hum,
}

/// Where the cable leaves the car.
fn drum(build: &VehicleBuild) -> Vec3 {
    let spec = build.model.spec();
    Vec3::new(0.0, 0.0, -spec.body_half_size.z)
}

/// Fires it, and pulls.
#[allow(clippy::too_many_arguments)]
pub(super) fn pull(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    slots: Res<UtilitySlots>,
    build: Res<VehicleBuild>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    spatial: SpatialQuery,
    colliders: Query<&ColliderOf>,
    mut winch: ResMut<Winch>,
    mut shake: ResMut<CameraShake>,
    mut commands: Commands,
    mut cars: Query<(Entity, Forces), (With<Car>, Without<AiCar>)>,
    mut others: Query<Forces, (With<AiCar>, Without<Car>)>,
) {
    if physics.is_paused() {
        return;
    }
    let (Ok((car, mut forces)), Ok(camera)) = (cars.single_mut(), cameras.single()) else {
        return;
    };
    if !slots.working(Utility::Winch) {
        winch.line = None;
        winch.spent = false;
        return;
    }
    let from = forces.position() + forces.rotation() * drum(&build);
    if winch.line.is_none() {
        if winch.spent {
            return;
        }
        let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop])
            .with_excluded_entities([car]);
        let (eye, look) = (camera.translation(), camera.forward());
        // What the sight is on, and then what is in the hook's way there.
        let seen = spatial.cast_ray(eye, look, 400.0, true, &filter);
        let aim = eye + look * seen.map_or(400.0, |hit| hit.distance);
        let Ok(way) = Dir3::new(aim - from) else {
            return;
        };
        let hit = spatial.cast_ray(from, way, REACH, true, &filter);
        let far = hit.map_or(REACH, |hit| hit.distance);
        let end = from + way * far;
        let hold = match hit {
            None => Hold::Nothing,
            Some(hit) => {
                let body = colliders.get(hit.entity).map_or(hit.entity, |of| of.body);
                match others.get(body) {
                    Ok(other) => {
                        let local = other.rotation().inverse() * (end - other.position());
                        Hold::Body(body, local)
                    }
                    Err(_) => Hold::Ground,
                }
            }
        };
        winch.line = Some(Line {
            end,
            hold,
            flown: 0.0,
            far,
        });
        commands.write_message(SoundCue::at(Sfx::Rack, from));
        return;
    }
    let mut loose = false;
    if let Some(line) = &mut winch.line {
        let dt = time.delta_secs();
        if line.flown < line.far {
            line.flown += FLIES * dt;
            if line.flown >= line.far && !matches!(line.hold, Hold::Nothing) {
                let at = line.end;
                commands.write_message(SoundCue::at(Sfx::HitMetal, at));
                commands.burst(move |p| particles::metal_sparks(p, at, Vec3::ZERO, 0.8));
                shake.add(0.15);
            }
            return;
        }
        let mut other = match line.hold {
            Hold::Nothing => {
                loose = true;
                None
            }
            Hold::Ground => None,
            Hold::Body(body, local) => {
                let other = others.get_mut(body).ok();
                loose = other.is_none();
                if let Some(other) = &other {
                    line.end = other.position() + other.rotation() * local;
                }
                other
            }
        };
        let to = line.end - from;
        let (far, way) = (to.length(), to.normalize_or_zero());
        loose |= far > REACH * 1.4;
        if !loose && far > SHORT {
            let theirs = other
                .as_ref()
                .map_or(Vec3::ZERO, |other| other.linear_velocity());
            let closing = (forces.linear_velocity() - theirs).dot(way);
            let pull = ((REELS - closing) * ANSWERS).clamp(0.0, PULLS);
            match &mut other {
                Some(other) => {
                    other.apply_linear_acceleration(-way * pull * DRAGS);
                    forces.apply_linear_acceleration(way * pull * RECOILS);
                }
                None => forces.apply_linear_acceleration(way * pull),
            }
        }
    }
    if loose {
        winch.line = None;
        winch.spent = true;
    }
}

/// Shows the cable and the hook, and lets the drum hum while it pulls.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut commands: Commands,
    server: Res<AssetServer>,
    build: Res<VehicleBuild>,
    winch: Res<Winch>,
    cars: Query<&Transform, With<Car>>,
    mut parts: Query<(Entity, &WinchPart, &mut Transform, Option<&Mesh3d>), Without<Car>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(line), Ok(car)) = (winch.line, cars.single()) else {
        for (part, ..) in &parts {
            commands.entity(part).try_despawn();
        }
        return;
    };
    let from = car.transform_point(drum(&build));
    let share = (line.flown / line.far.max(0.1)).min(1.0);
    let end = from.lerp(line.end, share) + Vec3::Y * 1e-3;
    let sag = if winch.pulls() { 0.0 } else { 0.02 };
    if parts.is_empty() {
        let stay = || DespawnOnExit::<AppState>(AppState::InGame);
        commands.spawn((
            Name::new("Winch cable"),
            WinchPart::Rope,
            Mesh3d(meshes.add(hanging_line(from, end, sag))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: LinearRgba::rgb(0.15, 0.69, 1.0) * 6.0,
                ..default()
            })),
            NotShadowCaster,
            bevy::camera::visibility::NoFrustumCulling,
            Transform::default(),
            stay(),
        ));
        let hook = commands
            .spawn((
                Name::new("Winch hook"),
                WinchPart::Hook,
                Mesh3d(model_mesh(&server, HOOK, 0)),
                MeshMaterial3d(model_paint(&server, HOOK, 0)),
                Transform::from_translation(from),
                stay(),
            ))
            .id();
        commands.spawn((
            Mesh3d(model_mesh(&server, HOOK, 1)),
            MeshMaterial3d(model_paint(&server, HOOK, 1)),
            Transform::default(),
            ChildOf(hook),
        ));
        return;
    }
    let mut hums = false;
    for (entity, part, mut place, mesh) in &mut parts {
        match part {
            WinchPart::Rope => {
                if let Some(mut mesh) = mesh.and_then(|mesh| meshes.get_mut(&mesh.0)) {
                    *mesh = hanging_line(from, end, sag);
                }
            }
            WinchPart::Hook => {
                let way = (end - from).normalize_or(Vec3::NEG_Z);
                *place = Transform::from_translation(end - way * 0.4).looking_to(way, Vec3::Y);
            }
            WinchPart::Hum if winch.pulls() => {
                place.translation = from;
                hums = true;
            }
            WinchPart::Hum => commands.entity(entity).try_despawn(),
        }
    }
    if winch.pulls() && !hums {
        commands.spawn((
            Name::new("Winch drum"),
            WinchPart::Hum,
            Drone {
                sfx: Sfx::Winch,
                reach: 10.0,
                speed: 1.2,
                level: 0.8,
            },
            Transform::from_translation(from),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}
