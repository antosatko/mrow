//! The fight with the wrecks off the Reefs. When the lighthouse is put out
//! by night and the player drives onto the pier, the monitor and its two
//! gunboats wake: they rise from under the sea floor, where only a faint glow by
//! night gives them away (`wake/lure.rs`), and sail about (`wake/voyage.rs`), train
//! their guns and open fire (`weapons/naval.rs`). Gun
//! mounts can be shot out one by one. Sent back down, they leave a chest for
//! the harpoon gun to reel in, and stay away until the next night
//! (`Visits::laid`). Lighting the lighthouse or leaving ends it too.

mod chest;
mod lure;
mod voyage;

use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};
use mrow_core::state::AppState;

use super::{
    Ship, Wrecked,
    guns::Gun,
    hitboxes::{End, ShipPart},
    lights::{self, Lights},
    mounts::{MachineGun, Turntable},
};
use crate::{
    GameplaySet,
    audio::{Movement, Score, Sfx, SoundCue},
    bosses::{Boss, BossFight, Plated, PlatedDamage},
    camera::CameraShake,
    car::Car,
    environment::MistLamp,
    mode::with_enemies,
    particles::{self, Burst as _},
    reefs::Coasts,
    visits::Visits,
    weapons::{ShotRng, WeaponAssets, explosion},
    weather::Weather,
};

/// How dark it must be, as `Day::night`.
const DARK: f32 = 0.5;
/// Seconds from the first sound to the first shot.
const WAKING: f32 = voyage::EMERGENCE;
/// Farther than this from the gun the player has got away.
const LEASH: f32 = 340.0;
/// Health of the big one and of a gunboat.
const HEALTH: (f32, f32) = (3_000.0, 1_200.0);
/// What it takes to shoot out a gun and a machine gun, and the share of the
/// ship's health that goes with it.
const MOUNT: (f32, f32) = (450.0, 160.0);
const LOSS: f32 = 0.08;
/// How much more a hit on the engine room does.
const ENGINE: f32 = 1.5;
/// Seconds between salvos of the big one and of a gunboat; the share of
/// health under which the big one's after guns join in; and how much quicker
/// all get toward the end.
const SALVO: (f32, f32) = (6.5, 4.6);
const CORNERED: f32 = 0.6;
const HURRY: f32 = 0.35;
/// How much of the way the player will have gone guns aim for, and how far
/// off they may be (m).
const LEAD: f32 = 0.55;
const SCATTER: f32 = 7.0;
/// Reach of the machine guns, and the seconds one ship's fire before the next
/// one's take over.
const REACH: f32 = 240.0;
const TURN: f32 = 4.0;
/// Seconds from the last ship's end to the reward.
const HUSH: f32 = 2.4;
/// The light of drowned lamps.
const GLOW: LinearRgba = LinearRgba::rgb(0.25, 1.0, 0.62);
const LUMENS: f32 = 6.0e7;
/// Takes the wrecks of a coast away, whatever state they are in. New ones lie
/// there once they may.
#[derive(Message, Clone, Copy, Debug)]
pub(super) struct Refloat(pub IVec2);

#[derive(Resource, Default)]
struct Fight {
    coast: Option<IVec2>,
    stage: Stage,
    /// Seconds in this stage.
    clock: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Asleep,
    Waking,
    Fighting,
    /// All are going down; whether the chest is out.
    Won(bool),
}

/// On the hull of a wreck that has woken.
#[derive(Component)]
struct Woken {
    /// The entity of its look, which its guns know it by.
    look: Entity,
    ship: Ship,
    whole: f32,
    /// Seconds until its next salvo, and until its next puff of smoke.
    due: f32,
    /// Its turn to use machine guns.
    turn: u32,
    smoke: f32,
    /// Damage each mount has taken, and those shot out.
    worn: Vec<(ShipPart, f32)>,
    broken: Vec<ShipPart>,
    /// Seconds it has been going down.
    sunk: Option<f32>,
}

/// The glow of a woken ship.
#[derive(Component)]
struct Ghost;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Fight>()
        .add_message::<Refloat>()
        .add_systems(OnEnter(AppState::InGame), |mut fight: ResMut<Fight>| {
            *fight = default();
        })
        .add_systems(
            Update,
            (lure::bury.after(super::station), lure::breathe)
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            (
                rouse,
                voyage::chart,
                voyage::sail,
                hurt,
                attack,
                smoulder,
                voyage::sink,
                chest::float,
                chest::open,
            )
                .chain()
                .in_set(GameplaySet::Simulation)
                .before(super::mounts::turn)
                .run_if(|time: Res<Time<Physics>>| !time.is_paused())
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        );
}

/// What starts and ends the fight.
#[derive(SystemParam)]
struct Night<'w> {
    coasts: Res<'w, Coasts>,
    weather: Res<'w, Weather>,
    visits: ResMut<'w, Visits>,
    score: ResMut<'w, Score>,
    boss: ResMut<'w, BossFight>,
    refloat: MessageWriter<'w, Refloat>,
    cues: MessageWriter<'w, SoundCue>,
}

#[allow(clippy::too_many_arguments)]
fn rouse(
    time: Res<Time>,
    mut fight: ResMut<Fight>,
    mut night: Night,
    lamps: Res<Lights>,
    server: Res<AssetServer>,
    cars: Query<&Transform, With<Car>>,
    wrecks: Query<(Entity, &Ship, &Wrecked, &ChildOf)>,
    hulls: Query<(&GlobalTransform, &Transform), Without<Car>>,
    woken: Query<(&Woken, &Plated, &GlobalTransform)>,
    (children, names): (Query<&Children>, Query<&Name>),
    mut shake: ResMut<CameraShake>,
    mut commands: Commands,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let player = car.translation;
    fight.clock += time.delta_secs();
    let Some(coast) = fight.coast else {
        if night.weather.day().night < DARK {
            return;
        }
        let Some(coast) = night.coasts.on_pier(player) else {
            return;
        };
        if !night.coasts.dark(coast) || night.visits.laid(coast, night.weather.tonight()) {
            return;
        }
        let ships: Vec<_> = (wrecks.iter())
            .filter(|(look, _, wreck, _)| wreck.0 == coast && children.contains(*look))
            .collect();
        // The big one's model may still be loading.
        if !ships.iter().any(|(_, ship, ..)| ship.big()) {
            return;
        }
        for (index, (look, ship, _, hull)) in ships.into_iter().enumerate() {
            let hull = hull.parent();
            let whole = if ship.big() { HEALTH.0 } else { HEALTH.1 };
            let rest = hulls
                .get(hull)
                .map_or(Transform::IDENTITY, |(_, rest)| *rest);
            commands.entity(hull).insert((
                voyage::cast_off(rest, ship.big()),
                Plated { health: whole },
                Woken {
                    look,
                    ship: *ship,
                    whole,
                    due: WAKING + 1.3 * index as f32,
                    turn: index as u32,
                    smoke: 0.0,
                    worn: Vec::new(),
                    broken: Vec::new(),
                    sunk: None,
                },
            ));
            commands.spawn((
                Ghost,
                PointLight {
                    color: GLOW.into(),
                    intensity: 0.0,
                    range: 75.0,
                    ..default()
                },
                MistLamp {
                    tint: GLOW,
                    strength: 0.0,
                },
                Transform::from_xyz(0.0, 7.0, -2.0),
                ChildOf(look),
            ));
            let at = hulls.get(hull).map_or(player, |(at, _)| at.translation());
            night.cues.write(SoundCue::at(Sfx::Groan, at));
            if ship.big()
                && let Some(mount) = (children.iter_descendants(look))
                    .find(|part| names.get(*part).is_ok_and(|n| n.as_str() == "searchlight"))
            {
                let to = hulls.get(hull).map_or(Vec3::NEG_Z, |(hull, _)| {
                    hull.affine().inverse().transform_point3(player)
                });
                lights::light(&mut commands, &lamps, mount, (-to.x).atan2(-to.z));
            }
        }
        shake.add(0.5);
        night.score.0 = Movement::Wrecks;
        *fight = Fight {
            coast: Some(coast),
            stage: Stage::Waking,
            clock: 0.0,
        };
        info!("The wrecks off {coast} wake");
        return;
    };

    let gun = night.coasts.gun(coast);
    let gone = gun.is_none_or(|gun| gun.translation.distance(player) > LEASH);
    let won = matches!(fight.stage, Stage::Won(_));
    if !won && (gone || !night.coasts.dark(coast) || woken.is_empty() && fight.clock > 1.0) {
        info!("The wrecks off {coast} lie down again");
        night.refloat.write(Refloat(coast));
        night.score.0 = Movement::Calm;
        night.boss.0 = None;
        *fight = default();
        return;
    }
    let left: f32 = woken.iter().map(|(_, hull, _)| hull.health.max(0.0)).sum();
    let whole: f32 = woken.iter().map(|(ship, ..)| ship.whole).sum();
    let share = left / whole.max(1.0);
    let next = |stage| Fight {
        coast: Some(coast),
        stage,
        clock: 0.0,
    };
    match fight.stage {
        Stage::Asleep => {}
        Stage::Waking => {
            if fight.clock > WAKING * 0.5 {
                night.boss.0 = Some((Boss::Wrecks, share));
            }
            if fight.clock > WAKING {
                *fight = next(Stage::Fighting);
            }
        }
        Stage::Fighting => {
            night.boss.0 = Some((Boss::Wrecks, share));
            if share <= 0.0 && !woken.is_empty() {
                night.score.0 = Movement::Calm;
                night.boss.0 = None;
                let tonight = night.weather.tonight();
                night.visits.lay(coast, tonight);
                *fight = next(Stage::Won(false));
            }
        }
        Stage::Won(false) => {
            if fight.clock < HUSH {
                return;
            }
            fight.stage = Stage::Won(true);
            night.cues.write(SoundCue::flat(Sfx::ScoreWon));
            let from = (woken.iter())
                .find(|(ship, ..)| ship.ship.big())
                .map(|(.., place)| place.translation());
            if let (Some(gun), Some(from)) = (gun, from) {
                let rest = gun.translation + gun.rotation * chest::OFFING;
                chest::set_afloat(&mut commands, &server, from, rest.xz());
            }
        }
        Stage::Won(true) => {
            if fight.clock > voyage::SINKING + 1.0 {
                night.refloat.write(Refloat(coast));
                *fight = default();
            }
        }
    }
}

/// What a mount takes before it is out of the fight; nothing for the rest.
fn toughness(part: ShipPart) -> Option<f32> {
    match part {
        ShipPart::Turret(_) => Some(MOUNT.0),
        ShipPart::MachineGun(_) => Some(MOUNT.1),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn hurt(
    mut damage: MessageReader<PlatedDamage>,
    mut ships: Query<(&mut Woken, &mut Plated, &GlobalTransform)>,
    parts: Query<(&ShipPart, &GlobalTransform)>,
    children: Query<&Children>,
    colliders: Query<(), With<Collider>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    for hit in damage.read() {
        let Ok((mut ship, mut hull, place)) = ships.get_mut(hit.body) else {
            continue;
        };
        if ship.sunk.is_some() {
            continue;
        }
        let mut amount = hit.amount;
        if let Ok((&part, at)) = parts.get(hit.part) {
            if part == ShipPart::Engine {
                amount *= ENGINE;
            }
            // The smaller mounts of a gunboat hold half as much.
            let small = if ship.ship.big() { 1.0 } else { 0.5 };
            if let Some(most) = toughness(part)
                && !ship.broken.contains(&part)
            {
                let index = (ship.worn.iter()).position(|(other, _)| *other == part);
                let index = index.unwrap_or_else(|| {
                    ship.worn.push((part, 0.0));
                    ship.worn.len() - 1
                });
                ship.worn[index].1 += hit.amount;
                if ship.worn[index].1 >= most * small {
                    ship.broken.push(part);
                    amount += ship.whole * LOSS;
                    explosion(
                        &mut commands,
                        &assets,
                        &mut rng,
                        at.translation(),
                        Vec3::Y,
                        3.5,
                    );
                }
            }
        }
        hull.health -= amount;
        if hull.health > 0.0 {
            continue;
        }
        ship.sunk = Some(0.0);
        let at = place.translation();
        cues.write(SoundCue::at(Sfx::WreckSink, at));
        explosion(
            &mut commands,
            &assets,
            &mut rng,
            at + Vec3::Y * 2.5,
            Vec3::Y,
            9.0,
        );
        let shapes = (children.iter_descendants(hit.body)).filter(|part| colliders.contains(*part));
        for shape in shapes.chain([hit.body]) {
            commands.entity(shape).insert(ColliderDisabled);
        }
    }
}

/// Trains the guns on the player and opens fire.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn attack(
    time: Res<Time>,
    fight: Res<Fight>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut ships: Query<(&mut Woken, &Plated, &GlobalTransform)>,
    mut tables: Query<&mut Turntable>,
    mut guns: Query<(&mut Gun, &mut Transform, &GlobalTransform), Without<Car>>,
    mut small: Query<(&mut MachineGun, &ChildOf)>,
    mut rng: ResMut<ShotRng>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let player = car.translation;
    let fighting = fight.stage == Stage::Fighting;
    let turn = (fight.clock / TURN) as u32 % 3;
    for (mut ship, hull, place) in &mut ships {
        let up = ship.sunk.is_none();
        let to = place.affine().inverse().transform_point3(player);
        let bearing = (-to.x).atan2(-to.z);
        for mut table in &mut tables {
            if up && table.ship == ship.look && !ship.broken.contains(&ShipPart::Turret(table.end))
            {
                table.wanted = bearing;
            }
        }
        let share = hull.health / ship.whole;
        for (mut gun, mount) in &mut small {
            let Ok(table) = tables.get(mount.parent()) else {
                continue;
            };
            if table.ship != ship.look {
                continue;
            }
            let shoots = up
                && fighting
                && !ship.broken.contains(&ShipPart::MachineGun(table.end))
                && ship.turn == turn
                && to.length() < REACH
                && (!ship.ship.big() || share < CORNERED);
            gun.target = shoots.then_some(player + Vec3::Y * 0.4);
        }
        if !up {
            continue;
        }
        ship.due -= time.delta_secs();
        if !fighting || ship.due > 0.0 {
            continue;
        }
        let every = if ship.ship.big() { SALVO.0 } else { SALVO.1 };
        ship.due = every * (1.0 - HURRY * (1.0 - share)) * (0.85 + 0.3 * rng.next());
        for (mut gun, mut barrels, at) in &mut guns {
            let end = if gun.aft { End::Aft } else { End::Fore };
            if gun.ship != ship.look
                || ship.broken.contains(&ShipPart::Turret(end))
                || (gun.aft && ship.ship.big() && share > CORNERED)
            {
                continue;
            }
            let caliber = gun.caliber();
            let off = rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * SCATTER;
            let target = player + velocity.0.with_y(0.0) * caliber.flight * LEAD + off;
            let throw = caliber.lob(at.translation(), target);
            barrels.rotation = Quat::from_rotation_x(throw.y.atan2(throw.xz().length()));
            gun.target = Some(target);
            gun.due = Some(if gun.aft { 0.7 } else { 0.0 });
        }
    }
}

/// Smoke and flames on ships that are hurt, and their ghostly light.
fn smoulder(
    time: Res<Time>,
    fight: Res<Fight>,
    mut ships: Query<(&mut Woken, &Plated, &GlobalTransform)>,
    mut glows: Query<(&mut PointLight, &mut MistLamp, &ChildOf), With<Ghost>>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    let lit = match fight.stage {
        Stage::Waking => (fight.clock / WAKING).clamp(0.0, 1.0),
        _ => 1.0,
    };
    // Unsteady, like something shorted by the sea.
    let now = time.elapsed_secs_wrapped();
    let flicker = 0.8 + 0.2 * (now * 9.0).sin() * (now * 2.3).sin();
    for (mut light, mut mist, look) in &mut glows {
        let left = (ships.iter())
            .find(|(ship, ..)| ship.look == look.parent())
            .and_then(|(ship, ..)| ship.sunk)
            .map_or(1.0, |age| (1.0 - age / voyage::SINKING * 1.6).max(0.0));
        light.intensity = LUMENS * lit * flicker * left;
        mist.strength = 5.0 * lit * flicker * left;
    }
    for (mut ship, hull, place) in &mut ships {
        ship.smoke -= dt;
        let share = hull.health.max(0.0) / ship.whole;
        if ship.smoke > 0.0 || ship.sunk.is_some_and(|age| age > voyage::SINKING * 0.4) {
            continue;
        }
        ship.smoke = 0.12;
        let long = if ship.ship.big() { 14.0 } else { 7.5 };
        let mut spots = Vec::new();
        for part in &ship.broken {
            match part {
                ShipPart::Turret(End::Fore) => spots.push(-long),
                ShipPart::Turret(End::Aft) => spots.push(long),
                _ => {}
            }
        }
        if share < 0.5 {
            spots.push(0.0);
        }
        for z in spots {
            let at = place.transform_point(Vec3::new(0.0, 2.6, z));
            commands.burst(move |p| particles::flames(p, at, 1.6));
        }
    }
}
