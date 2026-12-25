//! How the wrecks look for the player. They know nothing but what they see
//! and hear: the monitor's searchlight finds a car in its beam unless rock or
//! land stands between, gunboats see one close by, and a shot gives away
//! about where it came from. With the lamp shot out she throws star shells.
//! What they know is in `Hunt`, which the guns (`battle.rs`) and the helm
//! (`crew.rs`) go by. Between hunts the lamp asks the dark lighthouse a
//! question (`morse.rs`).

use avian3d::prelude::*;
use bevy::{light::NotShadowCaster, prelude::*};
use mrow_core::state::AppState;

use super::{Fight, Role, Stage, Woken, morse, voyage::Course};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    layers::GameLayer,
    reefs::{Coasts, beam_cone},
    ships::{ShipPart, lights::Lights},
    terrain::{Terrain, WATER_LEVEL},
    weapons::{PlayerShot, ShotRng, WeaponAssets},
    weather::Weather,
};

/// The beam: half its angle, its reach on a clear night and in fog, and its
/// light.
const SPREAD: f32 = 0.05;
const REACH: (f32, f32) = (360.0, 250.0);
const BEAM: f32 = 1.9e9;
const COLOR: Color = Color::srgb(0.72, 1.0, 0.84);
/// How bright its air is, dark and clear, and in fog.
const AIR: (f32, f32) = (0.07, 0.12);
/// How fast it turns, searching and following (radians a second): a car at
/// speed can outrun it, sooner when she is near.
const TURNS: (f32, f32) = (0.2, 0.125);
/// Seconds in the beam until she is sure, and out of it until she has lost
/// the car; and how sure she still is by then.
const SURE: f32 = 1.1;
const LOSES: f32 = 6.0;
const LOST: f32 = 0.3;
/// How near a gunboat sees the car by itself, on a clear night and in fog.
const GLIMPSE: (f32, f32) = (95.0, 65.0);
/// How far off, each way, she takes the place of a shot she hears (m).
const HEARD: f32 = 13.0;
/// How far to the sides she searches at first, how much farther each second,
/// and at most (m).
const SEARCH: (f32, f32, f32) = (14.0, 2.2, 75.0);
/// Seconds between her guesses at where shots come from.
const GUESSES: f32 = 1.5;
/// What she begins a search with: seconds after which a place is not worth
/// shelling any more.
const STALE: f32 = 15.0;
/// Seconds without a trace until she asks again.
const GIVES_UP: f32 = 48.0;
/// Star shells: seconds between them, how high they open, how far they
/// light, how fast they fall and how long they burn.
const FLARES: f32 = 15.0;
const FLARE_HIGH: f32 = 48.0;
const FLARE_LIGHTS: f32 = 52.0;
const FLARE_FALLS: f32 = 3.2;
const FLARE_BURNS: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mind {
    /// Signalling to the lighthouse: which question, and seconds into it.
    Asks(usize, f32),
    Hunts,
}

/// What the wrecks know of the player.
#[derive(Resource)]
pub(super) struct Hunt {
    pub mind: Mind,
    /// How sure they are of the car, 0 to 1, and whether they are after it.
    sure: f32,
    pub chasing: bool,
    /// Where they take it to be.
    pub known: Vec3,
    /// Seconds since anything gave that away.
    pub cold: f32,
    asked: usize,
    flare: f32,
    lit: bool,
    /// Seconds since she last guessed where shots come from.
    guess: f32,
}

impl Default for Hunt {
    fn default() -> Self {
        Self {
            mind: Mind::Asks(0, 0.0),
            sure: 0.0,
            chasing: false,
            known: Vec3::ZERO,
            cold: STALE,
            guess: GUESSES,
            asked: 0,
            flare: 6.0,
            lit: false,
        }
    }
}

impl Hunt {
    pub(super) fn from(known: Vec3) -> Self {
        Self { known, ..default() }
    }
}

/// The monitor's searchlight, on its mount: where it looks in the world,
/// turned and tilted, and the parts that shine.
#[derive(Component)]
pub(super) struct DeadLamp {
    look: Entity,
    turned: f32,
    tilted: f32,
    beam: Entity,
    air: Entity,
    lens: Entity,
}

/// A star shell coming down.
#[derive(Component)]
pub(super) struct Flare(f32);

/// Lights the searchlight on `mount` of the ship whose look is `look`.
pub(super) fn light(
    commands: &mut Commands,
    lights: &Lights,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    (look, mount): (Entity, Entity),
    turned: f32,
) {
    let lens = lights.lens(commands, mount);
    let beam = commands
        .spawn((
            SpotLight {
                color: COLOR,
                intensity: 0.0,
                range: REACH.0,
                inner_angle: SPREAD * 0.5,
                outer_angle: SPREAD * 1.3,
                ..default()
            },
            Transform::from_xyz(0.0, 0.88, -0.45),
            Visibility::default(),
            ChildOf(mount),
        ))
        .id();
    let air = commands
        .spawn((
            Mesh3d(meshes.add(beam_cone(REACH.0, SPREAD))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::BLACK,
                unlit: true,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                fog_enabled: false,
                ..default()
            })),
            NotShadowCaster,
            Transform::default(),
            ChildOf(beam),
        ))
        .id();
    commands.entity(mount).insert(DeadLamp {
        look,
        turned,
        tilted: 0.0,
        beam,
        air,
        lens,
    });
}

/// What there is to see the car by.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Eyes<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    parts: Query<'w, 's, (), With<ShipPart>>,
}

impl Eyes<'_, '_> {
    /// Whether nothing but a ship stands between `from`, by the car or on
    /// land, and `to` out at sea.
    pub(super) fn clear(&self, from: Vec3, to: Vec3) -> bool {
        let Ok(way) = Dir3::new(to - from) else {
            return true;
        };
        let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
        (self.spatial)
            .cast_ray(from, way, from.distance(to), true, &ground)
            .is_none_or(|hit| self.parts.contains(hit.entity))
    }
}

/// Finds out whether they see or hear the car, and what they make of it.
#[allow(clippy::too_many_arguments)]
pub(super) fn notice(
    time: Res<Time>,
    fight: Res<Fight>,
    weather: Res<Weather>,
    eyes: Eyes,
    mut hunt: ResMut<Hunt>,
    mut shots: MessageReader<PlayerShot>,
    cars: Query<&Transform, With<Car>>,
    ships: Query<(&Woken, &Course)>,
    lamps: Query<(&DeadLamp, &GlobalTransform)>,
    flares: Query<&Transform, With<Flare>>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
) {
    let heard = shots.read().last().copied();
    let Ok(car) = cars.single() else {
        return;
    };
    if !fight.stage.fighting() || fight.mourning > 0.0 {
        hunt.sure = 0.0;
        hunt.chasing = false;
        return;
    }
    let dt = time.delta_secs();
    let player = car.translation + Vec3::Y * 1.1;
    let haze = weather.look().haze;
    let reach = REACH.0.lerp(REACH.1, haze);
    let captain = ships.iter().find(|(ship, _)| ship.role == Role::Captain);

    let searching = hunt.mind == Mind::Hunts && fight.stage != Stage::LastRun;
    let beamed = searching
        && lamps.iter().any(|(lamp, place)| {
            let to = player - place.translation();
            let far = to.length();
            let way = way(lamp.turned, lamp.tilted);
            captain.is_some_and(|(ship, _)| ship.sees())
                && far < reach
                && way.angle_between(to) < SPREAD + 2.5 / far
                && eyes.clear(player, place.translation())
        });
    let glimpse = GLIMPSE.0.lerp(GLIMPSE.1, haze);
    let glimpsed = ships.iter().any(|(ship, course)| {
        let at = Vec3::new(course.at.x, WATER_LEVEL + 3.5, course.at.y);
        ship.role != Role::Captain
            && ship.sunk.is_none()
            && at.distance(player) < glimpse
            && eyes.clear(player, at)
    });
    let flared =
        (flares.iter()).any(|flare| flare.translation.xz().distance(player.xz()) < FLARE_LIGHTS);
    hunt.lit = beamed || flared;

    hunt.cold += dt;
    hunt.guess += dt;
    if beamed || glimpsed || flared {
        let slower = if beamed { 1.0 } else { 0.6 };
        hunt.sure = (hunt.sure + dt / SURE * slower).min(1.0);
        if hunt.sure > 0.5 {
            hunt.known = car.translation;
            hunt.cold = 0.0;
        }
    } else {
        hunt.sure = (hunt.sure - dt / LOSES).max(0.0);
    }
    if !hunt.chasing && hunt.sure >= 1.0 {
        hunt.chasing = true;
        info!("The wrecks have found the car");
        hunt.mind = Mind::Hunts;
        if let Some((_, course)) = captain {
            let at = Vec3::new(course.at.x, WATER_LEVEL + 4.0, course.at.y);
            cues.write(SoundCue::at(Sfx::ShipHorn, at).gain(0.8));
        }
    } else if hunt.chasing && hunt.sure < LOST {
        hunt.chasing = false;
        info!("The wrecks have lost the car");
    }
    if let Some(PlayerShot(at)) = heard
        && !hunt.chasing
    {
        // She does not follow every round of a burst, but keeps up with a
        // car that shoots as it drives.
        if hunt.guess > GUESSES {
            hunt.guess = 0.0;
            let off = rng.jitter() * 2.0 * Vec3::new(HEARD, 0.0, HEARD);
            hunt.known = at + off;
        }
        hunt.cold = 0.0;
        hunt.mind = Mind::Hunts;
    }
}

fn way(turned: f32, tilted: f32) -> Vec3 {
    Quat::from_rotation_y(turned) * Quat::from_rotation_x(tilted) * Vec3::NEG_Z
}

/// Turns the lamp where her mind is, and lets it speak.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn look_about(
    time: Res<Time>,
    fight: Res<Fight>,
    weather: Res<Weather>,
    terrain: Res<Terrain>,
    coasts: Res<Coasts>,
    spatial: SpatialQuery,
    mut hunt: ResMut<Hunt>,
    ships: Query<&Woken>,
    mut lamps: Query<(&mut DeadLamp, &mut Transform, &GlobalTransform, &ChildOf)>,
    parents: Query<&GlobalTransform>,
    mut beams: Query<(&mut SpotLight, &mut Transform), Without<DeadLamp>>,
    mut airs: Query<
        (&mut Transform, &MeshMaterial3d<StandardMaterial>),
        (Without<DeadLamp>, Without<SpotLight>),
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Query<&mut Visibility>,
    mut cues: MessageWriter<SoundCue>,
    mut before: Local<bool>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs_wrapped());
    let Some(tower) = fight.coast.and_then(|coast| coasts.light(coast)) else {
        return;
    };
    let lantern = tower + Vec3::Y * 17.0;
    let haze = weather.look().haze;
    for (mut lamp, mut mount, place, parent) in &mut lamps {
        let Some(ship) = ships.iter().find(|ship| ship.look == lamp.look) else {
            continue;
        };
        let at = place.translation();
        // Where to look, how fast, and whether the lamp is lit.
        let (mut target, mut rate, mut lit) = (lantern, TURNS.0, true);
        match fight.stage {
            Stage::Waking => lit = fight.clock > super::WAKING * 0.8,
            _ if fight.mourning > 0.0 => target = fight.fallen,
            Stage::Home => {}
            Stage::LastRun => {
                let clock = fight.clock % 7.0;
                lit = morse::lit(morse::PLEA, clock).unwrap_or(true);
            }
            _ => match hunt.mind {
                Mind::Asks(which, clock) => {
                    // She turns to it before she speaks.
                    let off = way(lamp.turned, lamp.tilted).angle_between(target - at);
                    let clock = if clock > 0.0 || off < 0.05 {
                        clock + dt
                    } else {
                        clock
                    };
                    match morse::lit(morse::QUESTIONS[which], clock) {
                        Some(on) => {
                            lit = on;
                            hunt.mind = Mind::Asks(which, clock);
                        }
                        None => {
                            hunt.asked += 1;
                            hunt.cold = STALE;
                            hunt.mind = Mind::Hunts;
                        }
                    }
                }
                Mind::Hunts if hunt.chasing => {
                    rate = TURNS.1;
                    target = hunt.known + Vec3::Y * 1.1;
                }
                Mind::Hunts => {
                    // Wider and wider about where it was.
                    let wide = (SEARCH.0 + SEARCH.1 * hunt.cold).min(SEARCH.2);
                    let across = (hunt.known - at).with_y(0.0).normalize_or_zero();
                    let across = Vec3::new(-across.z, 0.0, across.x);
                    let to = hunt.known + across * wide * (now * 0.46).sin();
                    let ground = terrain.height.height(to.x, to.z).max(WATER_LEVEL);
                    target = to.with_y(ground + 1.0);
                    if hunt.cold > GIVES_UP {
                        let which = 1 + hunt.asked % (morse::QUESTIONS.len() - 1);
                        hunt.mind = Mind::Asks(which, 0.0);
                    }
                }
            },
        }
        let to = target - at;
        let wanted = (-to.x).atan2(-to.z);
        let up = to.y.atan2(to.xz().length());
        let pi = std::f32::consts::PI;
        let off = (wanted - lamp.turned + pi).rem_euclid(2.0 * pi) - pi;
        let step = rate * dt;
        lamp.turned += off.clamp(-step, step);
        lamp.tilted += (up - lamp.tilted).clamp(-step, step);
        let ahead = way(lamp.turned, lamp.tilted);
        // The mount turns with the ship under it.
        let hull = parents.get(parent.parent()).map_or(Quat::IDENTITY, |hull| {
            hull.compute_transform().rotation.inverse()
        });
        let within = hull * ahead;
        mount.rotation = Quat::from_rotation_y((-within.x).atan2(-within.z));

        let burns = lit && ship.sees();
        if burns != *before {
            *before = burns;
            let signs = fight.stage == Stage::LastRun || matches!(hunt.mind, Mind::Asks(..));
            if signs && ship.sees() {
                cues.write(SoundCue::at(Sfx::LampShutter, at));
            }
        }
        let reach = REACH.0.lerp(REACH.1, haze);
        let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
        let long = Dir3::new(ahead)
            .ok()
            .and_then(|way| spatial.cast_ray(at + ahead * 30.0, way, reach - 30.0, true, &ground))
            .map_or(reach, |hit| hit.distance + 30.0);
        if let Ok((mut light, mut place)) = beams.get_mut(lamp.beam) {
            light.intensity = if burns { BEAM } else { 0.0 };
            place.rotation = Quat::from_rotation_x(within.y.clamp(-1.0, 1.0).asin());
        }
        if let Ok((mut place, look)) = airs.get_mut(lamp.air) {
            let share = long / REACH.0;
            let now = place.scale;
            place.scale = now.lerp(Vec3::splat(share), 1.0 - (-8.0 * dt).exp());
            let bright = if burns { AIR.0.lerp(AIR.1, haze) } else { 0.0 };
            if let Some(mut look) = materials.get_mut(&look.0) {
                look.base_color = Color::from(COLOR.to_linear() * bright).with_alpha(1.0);
            }
        }
        if let Ok(mut lens) = shown.get_mut(lamp.lens) {
            lens.set_if_neq(if burns {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

/// Without her lamp she throws star shells over where she takes the player
/// to be.
#[allow(clippy::too_many_arguments)]
pub(super) fn throw_flares(
    time: Res<Time>,
    fight: Res<Fight>,
    terrain: Res<Terrain>,
    assets: Res<WeaponAssets>,
    mut hunt: ResMut<Hunt>,
    ships: Query<(&Woken, &Course)>,
    mut flares: Query<(Entity, &mut Flare, &mut Transform, &mut PointLight)>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut flare, mut place, mut light) in &mut flares {
        flare.0 += dt;
        place.translation.y -= FLARE_FALLS * dt;
        let left = ((FLARE_BURNS - flare.0) / 1.5).clamp(0.0, 1.0) * (flare.0 / 0.3).min(1.0);
        light.intensity = 9.0e7 * left * (0.9 + 0.1 * (flare.0 * 31.0).sin());
        if flare.0 > FLARE_BURNS {
            commands.entity(entity).despawn();
        }
    }
    let blind = (ships.iter())
        .find(|(ship, _)| ship.role == Role::Captain)
        .filter(|(ship, _)| ship.sunk.is_none() && !ship.sees());
    let hunting = matches!(fight.stage, Stage::Muster | Stage::Fog) && fight.mourning <= 0.0;
    let Some((_, course)) = blind.filter(|_| hunting && !hunt.chasing) else {
        return;
    };
    hunt.mind = Mind::Hunts;
    hunt.flare -= dt;
    if hunt.flare > 0.0 {
        return;
    }
    hunt.flare = FLARES;
    let wide = (10.0 + hunt.cold).min(50.0);
    let over = hunt.known + rng.jitter() * 2.0 * Vec3::new(wide, 0.0, wide);
    let ground = terrain.height.height(over.x, over.z).max(WATER_LEVEL);
    let from = Vec3::new(course.at.x, WATER_LEVEL + 4.0, course.at.y);
    cues.write(SoundCue::at(Sfx::Mortar, from));
    let at = over.with_y(ground + FLARE_HIGH);
    cues.write(SoundCue::at(Sfx::Flare, at));
    commands.spawn((
        Name::new("Star shell"),
        Flare(0.0),
        Mesh3d(assets.sphere.clone()),
        MeshMaterial3d(assets.shell_glow.clone()),
        PointLight {
            color: COLOR,
            intensity: 0.0,
            range: 110.0,
            ..default()
        },
        Transform::from_translation(at).with_scale(Vec3::splat(0.7)),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}
