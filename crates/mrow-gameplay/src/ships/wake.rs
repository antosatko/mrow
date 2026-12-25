//! The fight with the wrecks off the Reefs: the story it tells, act by act.
//! When the lighthouse is put out by night and the player drives onto the
//! pier, the monitor and its two gunboats wake: they rise from under the sea
//! floor, where only a faint glow by night gives them away (`wake/lure.rs`).
//! They look for the light that should be there, and hunt who put it out:
//! what they know is `wake/hunt.rs`, what each does `wake/crew.rs`, how they
//! sail `wake/voyage.rs`, and their guns `wake/battle.rs`. First they hunt in
//! the open, then in fog. At last the captain runs for the lighthouse. Sunk,
//! they leave a chest and stay away until the next night (`Visits::laid`); if
//! the player lights the lighthouse for her, they go home (`wake/home.rs`).
//! Lighting it earlier, leaving, or daybreak ends the fight too.

mod battle;
mod chest;
mod crew;
mod home;
mod hunt;
mod lure;
mod morse;
mod voyage;
mod waters;

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::{ecs::system::SystemParam, prelude::*};
use mrow_core::state::AppState;

use super::{Ship, Wrecked, hitboxes::ShipPart, lights::Lights};
use crate::{
    GameplaySet,
    audio::{Movement, Score, Sfx, SoundCue},
    bosses::{Boss, BossFight, Plated, Truce},
    camera::CameraShake,
    car::Car,
    environment::MistLamp,
    mode::with_enemies,
    notifications::GameNotice,
    reefs::Coasts,
    shops::Scrap,
    terrain::Terrain,
    utilities::{Utilities, Utility},
    visits::Visits,
    weather::{Weather, WeatherKind},
};
use hunt::Hunt;
use waters::Waters;

/// How dark it must be, as `Day::night`.
const DARK: f32 = 0.5;
/// And how dark, under which the dead lie down again.
const DAWN: f32 = 0.2;
/// Seconds from the first sound until they look about.
const WAKING: f32 = voyage::EMERGENCE;
/// Farther than this from both gun and lighthouse the player has got away.
const LEASH: f32 = 340.0;
/// Health of the big one and of a gunboat.
const HEALTH: (f32, f32) = (3_600.0, 1_300.0);
/// The share of their health together under which the fog comes in.
const FOG: f32 = 0.74;
/// Seconds they mourn one of their own, and of those how many a shot does not
/// yet break the silence.
const MOURNING: f32 = 11.0;
const GRACE: f32 = 3.0;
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
    /// Seconds they still mourn the last one sunk, where that was, and
    /// whether the player did not let them.
    mourning: f32,
    fallen: Vec3,
    wrath: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Asleep,
    Waking,
    /// They hunt in the open.
    Muster,
    /// They hunt in the fog, dark, with only their bells to tell them by.
    Fog,
    /// The captain makes for the lighthouse.
    LastRun,
    /// It is lit for her.
    Home,
    /// All are going down; whether the chest is out.
    Won(bool),
}

impl Stage {
    fn fighting(self) -> bool {
        matches!(self, Self::Muster | Self::Fog | Self::LastRun)
    }
}

/// Which of the three it is (`wake/crew.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Captain,
    Loyal,
    Reckless,
}

/// On the hull of a wreck that has woken.
#[derive(Component)]
struct Woken {
    /// The entity of its look, which its guns know it by.
    look: Entity,
    ship: Ship,
    role: Role,
    whole: f32,
    /// Seconds until its next salvo, and until its next puff of smoke.
    due: f32,
    /// Its turn to use machine guns.
    turn: u32,
    smoke: f32,
    /// Seconds it still glows from being hit.
    flare: f32,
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
        .init_resource::<Hunt>()
        .init_resource::<Waters>()
        .add_message::<Refloat>()
        .add_systems(OnEnter(AppState::InGame), |mut fight: ResMut<Fight>| {
            *fight = default();
        })
        .add_systems(
            Update,
            (
                (lure::bury.after(super::station), lure::breathe).chain(),
                home::watch,
            )
                .in_set(GameplaySet::Simulation)
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            (
                (rouse, unfold).chain(),
                (hunt::notice, hunt::throw_flares),
                (crew::command, crew::drift, crew::toll),
                (home::sail_home, voyage::sail, home::show_lanterns).chain(),
                hunt::look_about,
                (battle::hurt, battle::attack, battle::smoulder).chain(),
                voyage::sink,
                (chest::float, chest::open).chain(),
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
    coasts: ResMut<'w, Coasts>,
    weather: ResMut<'w, Weather>,
    visits: ResMut<'w, Visits>,
    score: ResMut<'w, Score>,
    boss: ResMut<'w, BossFight>,
    refloat: MessageWriter<'w, Refloat>,
    cues: MessageWriter<'w, SoundCue>,
    notices: MessageWriter<'w, GameNotice>,
    gifts: (ResMut<'w, Utilities>, ResMut<'w, Scrap>),
}

/// Wakes the wrecks once the light is out and the player on the pier.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn rouse(
    mut fight: ResMut<Fight>,
    mut night: Night,
    terrain: Res<Terrain>,
    lamps: Res<Lights>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    cars: Query<&Transform, With<Car>>,
    wrecks: Query<(Entity, &Ship, &Wrecked, &ChildOf)>,
    hulls: Query<(&GlobalTransform, &Transform), Without<Car>>,
    (children, names): (Query<&Children>, Query<&Name>),
    mut shake: ResMut<CameraShake>,
    mut commands: Commands,
) {
    if fight.coast.is_some() || night.weather.day().night < DARK {
        return;
    }
    let Ok(player) = cars.single().map(|car| car.translation) else {
        return;
    };
    let Some(coast) = night.coasts.on_pier(player) else {
        return;
    };
    let gone = night.visits.laid(coast, night.weather.tonight()) || night.visits.rested(coast);
    let (Some(gun), true, false) = (night.coasts.gun(coast), night.coasts.dark(coast), gone) else {
        return;
    };
    let mut ships: Vec<_> = (wrecks.iter())
        .filter(|(look, _, wreck, _)| wreck.0 == coast && children.contains(*look))
        .filter_map(|(look, ship, _, hull)| {
            let (global, local) = hulls.get(hull.parent()).ok()?;
            Some((look, *ship, hull.parent(), *global, *local))
        })
        .collect();
    // The big one's model may still be loading.
    let Some(captain) = (ships.iter())
        .find(|(_, ship, ..)| ship.big())
        .map(|(.., global, _)| global.translation())
    else {
        return;
    };
    // The gunboat that lies nearer to her is the loyal one.
    ships.sort_by(|a, b| {
        let off = |place: &GlobalTransform| place.translation().distance_squared(captain);
        off(&a.3).total_cmp(&off(&b.3))
    });
    for (index, (look, ship, hull, global, local)) in ships.into_iter().enumerate() {
        let role = match index {
            0 => Role::Captain,
            1 => Role::Loyal,
            _ => Role::Reckless,
        };
        let whole = if ship.big() { HEALTH.0 } else { HEALTH.1 };
        let at = global.translation();
        commands.entity(hull).insert((
            voyage::cast_off(&global, &local),
            crew::Orders::from(at.xz(), index as u32),
            Plated { health: whole },
            Woken {
                look,
                ship,
                role,
                whole,
                due: 2.0 + 1.3 * index as f32,
                turn: index as u32,
                smoke: 0.0,
                flare: 0.0,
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
        night.cues.write(SoundCue::at(Sfx::Groan, at));
        if role == Role::Captain
            && let Some(mount) = (children.iter_descendants(look))
                .find(|part| names.get(*part).is_ok_and(|n| n.as_str() == "searchlight"))
        {
            let to = player - at;
            let turned = (-to.x).atan2(-to.z);
            let assets = (&mut *meshes, &mut *materials);
            hunt::light(
                &mut commands,
                &lamps,
                assets.0,
                assets.1,
                (look, mount),
                turned,
            );
        }
    }
    commands.insert_resource(Waters::chart(&terrain, coast, gun.translation.xz()));
    commands.insert_resource(Hunt::from(gun.translation));
    shake.add(0.5);
    night.score.0 = Movement::Wrecks;
    *fight = Fight {
        coast: Some(coast),
        stage: Stage::Waking,
        ..default()
    };
    info!("The wrecks off {coast} wake");
}

/// Moves the story on, and ends it.
fn unfold(
    time: Res<Time>,
    mut fight: ResMut<Fight>,
    mut night: Night,
    hunt: Res<Hunt>,
    server: Res<AssetServer>,
    cars: Query<&Transform, With<Car>>,
    woken: Query<(&Woken, &Plated, &GlobalTransform)>,
    hulls: Query<(Entity, Has<Truce>), With<Woken>>,
    mut commands: Commands,
) {
    let (Some(coast), Ok(car)) = (fight.coast, cars.single()) else {
        return;
    };
    let dt = time.delta_secs();
    fight.clock += dt;
    fight.mourning = (fight.mourning - dt).max(0.0);
    // Whether she sinks or goes home is not for a helicopter to decide.
    let truce = fight.mourning > 0.0 || !matches!(fight.stage, Stage::Muster | Stage::Fog);
    for (hull, held) in &hulls {
        if truce && !held {
            commands.entity(hull).insert(Truce);
        } else if held && !truce {
            commands.entity(hull).remove::<Truce>();
        }
    }
    let player = car.translation;
    let gun = night.coasts.gun(coast);
    let near = [gun.map(|gun| gun.translation), night.coasts.light(coast)]
        .into_iter()
        .flatten()
        .any(|place| place.distance(player) < LEASH);
    let lit = !night.coasts.dark(coast);
    let over = matches!(fight.stage, Stage::Won(_) | Stage::Home);
    if fight.stage == Stage::LastRun && lit {
        info!("The light is lit for the wrecks off {coast}");
        night.boss.0 = None;
        night.score.0 = Movement::Rest;
        fight.stage = Stage::Home;
        fight.clock = 0.0;
        fight.mourning = 0.0;
        return;
    }
    // They leave her lamp, wherever the player went meanwhile.
    if fight.stage == Stage::Home && (fight.clock > home::OVER || woken.is_empty()) {
        night.notices.write(GameNotice::Rested);
        night.visits.rest(coast);
        night.gifts.0.add(Utility::DrownedLamp);
        night.gifts.1.0 += home::SCRAP;
        night.leave(coast);
        *fight = default();
        return;
    }
    let dawn = night.weather.day().night < DAWN;
    let gone = gun.is_none() || woken.is_empty() && fight.clock > 1.0;
    if gone || !over && (!near || lit || dawn) {
        info!("The wrecks off {coast} lie down again");
        night.leave(coast);
        *fight = default();
        return;
    }
    let left: f32 = woken.iter().map(|(_, hull, _)| hull.health.max(0.0)).sum();
    let whole: f32 = woken.iter().map(|(ship, ..)| ship.whole).sum();
    let share = left / whole.max(1.0);
    let captain = woken.iter().find(|(ship, ..)| ship.role == Role::Captain);
    let hers = captain.map_or(0.0, |(ship, hull, _)| hull.health / ship.whole);
    let mut turn_to = None;
    match fight.stage {
        Stage::Asleep => {}
        Stage::Waking => {
            if fight.clock > WAKING * 0.5 {
                night.boss.0 = Some((Boss::Wrecks, share));
            }
            if fight.clock > WAKING {
                turn_to = Some(Stage::Muster);
            }
        }
        Stage::Muster | Stage::Fog | Stage::LastRun => {
            night.boss.0 = Some((Boss::Wrecks, share));
            night.score.0 = match fight.stage {
                Stage::Fog if !hunt.chasing => Movement::WrecksFar,
                _ if fight.mourning > 0.0 => Movement::WrecksFar,
                _ => Movement::Wrecks,
            };
            let quiet = fight.mourning <= 0.0;
            if woken.iter().all(|(ship, ..)| ship.sunk.is_some()) {
                night.score.0 = Movement::Calm;
                night.boss.0 = None;
                let tonight = night.weather.tonight();
                night.visits.lay(coast, tonight);
                turn_to = Some(Stage::Won(false));
            } else if quiet && fight.stage != Stage::LastRun && hers <= battle::LAST + 0.001 {
                night.notices.write(GameNotice::LastRun);
                if let Some((.., place)) = captain {
                    let at = place.translation();
                    night.cues.write(SoundCue::at(Sfx::ShipLament, at));
                }
                night.weather.haunt(Some(WeatherKind::Fog));
                turn_to = Some(Stage::LastRun);
            } else if quiet && fight.stage == Stage::Muster && share < FOG {
                night.weather.haunt(Some(WeatherKind::Fog));
                turn_to = Some(Stage::Fog);
            }
        }
        Stage::Home => {}
        Stage::Won(false) => {
            if fight.clock < HUSH {
                return;
            }
            fight.stage = Stage::Won(true);
            night.weather.haunt(None);
            night.cues.write(SoundCue::flat(Sfx::ScoreWon));
            night.notices.write(GameNotice::Laid);
            if let (Some(gun), Some((.., from))) = (gun, captain) {
                let rest = gun.translation + gun.rotation * chest::OFFING;
                chest::set_afloat(&mut commands, &server, from.translation(), rest.xz());
            }
        }
        Stage::Won(true) => {
            if fight.clock > voyage::SINKING + 1.0 {
                night.refloat.write(Refloat(coast));
                *fight = default();
            }
        }
    }
    if let Some(stage) = turn_to {
        info!("The wrecks off {coast}: {stage:?}");
        fight.stage = stage;
        fight.clock = 0.0;
    }
}

impl Night<'_> {
    /// Gives the coast, its weather and its quiet back.
    fn leave(&mut self, coast: IVec2) {
        self.refloat.write(Refloat(coast));
        self.weather.haunt(None);
        self.coasts.shine_on(coast, None);
        self.score.0 = Movement::Calm;
        self.boss.0 = None;
    }
}
