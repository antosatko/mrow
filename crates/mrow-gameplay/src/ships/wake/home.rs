//! The other end of the fight. When the captain makes her last run for the
//! lighthouse and the player lights it, the guns stop. The beam finds her,
//! the sunk come up beside her with their lamps warm again, and they sail out
//! together into the fog. That coast is at peace for good (`Visits::rest`):
//! by night three small lamps ride far out.

use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use super::{
    Fight, Role, Stage, Woken,
    voyage::{Course, SINKING, going_down},
};
use crate::{
    audio::{Sfx, SoundCue},
    reefs::Coasts,
    terrain::WATER_LEVEL,
    visits::Visits,
    weather::Weather,
};

/// The light of lamps that burn again.
pub(super) const WARM: LinearRgba = LinearRgba::rgb(1.0, 0.62, 0.26);
/// Seconds after the light comes on until the sunk begin to rise and how
/// long that takes, until they answer the light, until they sail, and until
/// their lamps begin to fade and all is over.
const RISE: (f32, f32) = (6.0, 10.0);
const ANSWER: f32 = 17.0;
const SAILS: f32 = 21.0;
const FADES: (f32, f32) = (52.0, 64.0);
pub(super) const OVER: f32 = 66.0;
/// What else they leave.
pub(super) const SCRAP: u32 = 250;
/// How fast they leave (m/s), and how far they mean to go (m).
const PACE: f32 = 7.5;
const AWAY: f32 = 900.0;
/// Where the lamps of ships at peace ride: how far off the gun, and how far
/// apart (m); and how big they are drawn.
const FAR: (f32, f32) = (420.0, 34.0);
const LAMP: f32 = 0.9;

/// How far the lamps have turned from green to warm.
pub(super) fn warmth(clock: f32) -> f32 {
    ((clock - 3.0) / 5.0).clamp(0.0, 1.0)
}

/// How brightly they burn.
pub(super) fn shine(clock: f32) -> f32 {
    1.0 - ((clock - FADES.0) / (FADES.1 - FADES.0)).clamp(0.0, 1.0)
}

/// Raises the sunk, and sends all of them out.
#[allow(clippy::too_many_arguments)]
pub(super) fn sail_home(
    time: Res<Time>,
    fight: Res<Fight>,
    mut coasts: ResMut<Coasts>,
    mut ships: Query<(&mut Woken, &mut Course, &mut Transform, &mut Visibility)>,
    mut cues: MessageWriter<SoundCue>,
) {
    let (Stage::Home, Some(coast)) = (fight.stage, fight.coast) else {
        return;
    };
    let Some(gun) = coasts.gun(coast) else {
        return;
    };
    let dt = time.delta_secs();
    let (before, clock) = (fight.clock - dt, fight.clock);
    let now = |at: f32| before < at && at <= clock;
    for (mut ship, mut course, mut place, mut shown) in &mut ships {
        if clock <= dt * 2.0 {
            course.goal = None;
        }
        let at = course.at.extend(WATER_LEVEL + 4.0).xzy();
        if ship.role == Role::Captain {
            // The beam finds her, and goes with her.
            coasts.shine_on(coast, Some(at));
            if now(ANSWER) {
                cues.write(SoundCue::at(Sfx::ShipHorn, at));
            }
        }
        if now(ANSWER + 2.6 + 0.8 * ship.turn as f32) {
            cues.write(SoundCue::at(ship.role.bell(), at));
        }
        let (role, whole) = (ship.role, ship.whole);
        if let Some(age) = &mut ship.sunk {
            if clock > RISE.0 {
                shown.set_if_neq(Visibility::Inherited);
                *age -= dt * SINKING / RISE.1;
                *place = going_down(&course, role, whole, *age);
                if *age <= 0.0 {
                    ship.sunk = None;
                }
            }
        }
        if now(SAILS + 1.5 * ship.turn as f32) {
            let way = (course.at - gun.translation.xz()).normalize_or(Vec2::Y);
            course.goal = Some((course.at + way * AWAY, PACE));
        }
    }
}

/// The lamp a ship going home shows through the fog.
#[derive(Component)]
pub(super) struct Lantern;

/// Lights the lanterns of those going home, for the player to follow with
/// their eyes until the fog takes them.
pub(super) fn show_lanterns(
    fight: Res<Fight>,
    ghosts: Query<Entity, With<super::Ghost>>,
    mut lanterns: Query<&mut Transform, With<Lantern>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    if fight.stage != Stage::Home {
        return;
    }
    if lanterns.is_empty() {
        let mesh = meshes.add(Sphere::new(LAMP));
        let look = materials.add(lamplight());
        for ghost in &ghosts {
            commands.spawn((
                Lantern,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(look.clone()),
                NotShadowCaster,
                Transform::from_scale(Vec3::splat(0.001)),
                ChildOf(ghost),
            ));
        }
    }
    for mut lantern in &mut lanterns {
        // Never quite nothing, which has no inverse.
        let size = (warmth(fight.clock) * shine(fight.clock)).max(0.001);
        lantern.scale = Vec3::splat(size);
    }
}

fn lamplight() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::from(WARM * 3.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    }
}

/// A lamp of a ship at peace, off the coast in this cell.
#[derive(Component)]
pub(super) struct FarLamp(IVec2);

/// Shows the lamps off coasts at peace by night.
pub(super) fn watch(
    time: Res<Time>,
    weather: Res<Weather>,
    visits: Res<Visits>,
    coasts: Res<Coasts>,
    mut lamps: Query<(Entity, &FarLamp, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let night = weather.day().night > super::DARK;
    let now = time.elapsed_secs_wrapped();
    for (entity, lamp, mut place) in &mut lamps {
        if !night || coasts.gun(lamp.0).is_none() {
            commands.entity(entity).despawn();
            continue;
        }
        let phase = place.translation.x;
        place.translation.y = WATER_LEVEL + 3.6 + 0.25 * (now * 0.8 + phase).sin();
    }
    if !night {
        return;
    }
    for coast in visits.at_rest() {
        let Some(gun) = coasts.gun(coast) else {
            continue;
        };
        if lamps.iter().any(|(_, lamp, _)| lamp.0 == coast) {
            continue;
        }
        let look = materials.add(lamplight());
        for (side, size) in [(-1.0, 0.7), (0.0, 1.0), (1.2, 0.7)] {
            let off = Vec3::new(side * FAR.1, 0.0, FAR.0 + side * 9.0);
            commands.spawn((
                Name::new("Lamp far out"),
                FarLamp(coast),
                Mesh3d(meshes.add(Sphere::new(LAMP * size))),
                MeshMaterial3d(look.clone()),
                NotShadowCaster,
                Transform::from_translation(gun.translation + gun.rotation * off),
                DespawnOnExit::<AppState>(AppState::InGame),
            ));
        }
    }
}
