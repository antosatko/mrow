//! The Legion's armoured train. Shooting out the clock of a station calls it
//! up: it comes in off a line, passes the platforms and goes on down the
//! railway, or back the way it came where the railway ends. Left alone it only
//! drives by; once shot at, every gun is on the player (`armoured/guns.rs`).
//! Its wagons are broken one by one; without its engine it stands still. Its
//! engineers get broken ones going again (`armoured/engineers.rs`), and it
//! gives up once every armed one is broken at the same time. The
//! other trains flee it (`trains::Cleared`). A save keeps it on its way
//! (`armoured/saved.rs`).

mod engineers;
mod guns;
mod saved;

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};
use mrow_core::state::AppState;

pub use engineers::KitPrompt;
pub(crate) use saved::{RaidSnapshot, Returning, SavedRaid};

use super::{
    route::Route,
    trains::{self, Cleared},
};
use crate::{
    GameplaySet,
    audio::{Drone, Movement, Score, Sfx, SoundCue},
    bosses::{BlastArmour, Boss, BossFight, Plated, PlatedDamage},
    camera::CameraShake,
    car::Car,
    layers::GameLayer,
    mode::with_enemies,
    notifications::GameNotice,
    particles::{self, Burst as _, Particles},
    places::ClockBroken,
    shops::Scrap,
    terrain::{RailStop, Terrain},
    utilities::{Utilities, Utility},
    weapons::{Armory, ShotRng, Upgrade, WeaponAssets, explosion},
};

/// Seconds from the alarm to the train at the least.
const WARNING: f32 = 9.0;
/// How far from the station it starts (m).
const REACH: f32 = 430.0;
/// Its speed on the way, through the station, up to so far from its middle,
/// and in a fight (m/s).
const FAST: f32 = 16.0;
const SLOW: f32 = 9.0;
const PLATFORMS: f32 = 90.0;
const FIGHTING: f32 = 8.0;
/// How it picks up speed and brakes (m/s²).
const PULL: f32 = 0.9;
/// How far from the end of the railway its middle stops, and the seconds it
/// stands there before it goes back.
const HALT: f32 = 49.0;
const REST: f32 = 14.0;
/// Farther than this from it the player has got away (m), once it has come
/// near or been on its way this long (s).
const LEASH: f32 = 600.0;
const NEAR: f32 = 300.0;
const ARRIVAL: f32 = 75.0;
/// How much more a hit on the engine does while its vents stand open.
const BARED: f32 = 2.5;
/// The share of a blast's damage that gets through its armour.
const BLAST: f32 = 0.2;
/// Scrap for each wagon the first time it breaks, and for the whole train.
const SCRAP: (u32, u32) = (25, 200);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Flat,
    /// With the turret of a T-34, and of a KV-1.
    Turret,
    HeavyTurret,
    Engine,
    Assault,
    /// The workshop, which has no guns.
    Engineers,
}

impl Kind {
    const fn model(self) -> &'static str {
        match self {
            Self::Flat => "trains/armoured-flat-wagon.glb",
            Self::Turret => "trains/armoured-turret-car.glb",
            Self::HeavyTurret => "trains/armoured-turret-car-kv.glb",
            Self::Engine => "trains/armoured-engine.glb",
            Self::Assault => "trains/armoured-assault-car.glb",
            Self::Engineers => "trains/armoured-engineers-wagon.glb",
        }
    }

    const fn health(self) -> f32 {
        match self {
            Self::Flat => 240.0,
            Self::Turret => 540.0,
            Self::HeavyTurret => 660.0,
            Self::Engine => 940.0,
            Self::Assault => 525.0,
            Self::Engineers => 420.0,
        }
    }

    /// Whether it can fight. The train is beaten without those that can.
    const fn armed(self) -> bool {
        !matches!(self, Self::Engine | Self::Engineers)
    }

    /// Its body, standing on the rails.
    const fn size(self) -> Vec3 {
        match self {
            Self::Flat => Vec3::new(2.9, 1.9, 8.4),
            Self::Turret | Self::HeavyTurret => Vec3::new(2.9, 3.4, 14.0),
            Self::Engine => Vec3::new(3.0, 3.8, 16.2),
            Self::Assault => Vec3::new(2.9, 3.4, 14.0),
            Self::Engineers => Vec3::new(2.9, 3.2, 10.2),
        }
    }
}

/// The wagons: how far ahead of the train's middle each is, and whether it is
/// turned to look back. Saves know them by their place in this list, so new
/// ones go last.
const MAKE_UP: [(Kind, f32, bool); 7] = [
    (Kind::Flat, 38.95, false),
    (Kind::Turret, 27.6, false),
    (Kind::Engine, 12.3, false),
    (Kind::Assault, -13.4, false),
    (Kind::HeavyTurret, -27.6, true),
    (Kind::Flat, -38.95, true),
    (Kind::Engineers, -1.1, false),
];

/// One of them.
#[derive(Component)]
struct Wagon {
    kind: Kind,
    index: usize,
    ahead: f32,
    turned: bool,
    broken: bool,
    /// Whether it has paid its scrap.
    paid: bool,
    /// How far its repair has come, 0 to 1.
    mended: f32,
    /// Seconds until the next puff of smoke.
    smoke: f32,
}

impl Wagon {
    /// The wagon at `index` of the train, with that much health left.
    fn new(index: usize, health: f32) -> Self {
        let (kind, ahead, turned) = MAKE_UP[index];
        Self {
            kind,
            index,
            ahead,
            turned,
            broken: health <= 0.0,
            paid: health <= 0.0,
            mended: 0.0,
            smoke: 0.0,
        }
    }
}

#[derive(Resource, Default)]
pub(crate) struct Raid(Option<Run>);

/// A train on its way.
pub(crate) struct Run {
    stop: RailStop,
    route: Route,
    side: f32,
    /// The way along the route it looks, and the way it goes: 1 or -1.
    facing: f32,
    way: f32,
    stage: Stage,
    /// Whether the player has shot at it: only then does it fight.
    roused: bool,
    /// Whether it has been near the player.
    met: bool,
    /// Seconds since the alarm, and that it has stood at the end of the way.
    clock: f32,
    rested: f32,
    /// Where on the route its middle is, and its speed.
    x: f32,
    speed: f32,
    braked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Called,
    Running,
    /// Nothing on it can fight any more: it has given up and stands.
    Won,
}

impl Run {
    /// Where a wagon that far ahead of the middle stands.
    fn pose(&self, wagon: &Wagon) -> (Vec3, Quat) {
        let (at, rotation) = (self.route).pose(self.side, self.x + wagon.ahead * self.facing);
        let back = (self.facing < 0.0) != wagon.turned;
        let turn = if back { PI } else { 0.0 };
        (at, rotation * Quat::from_rotation_y(turn))
    }

    fn middle(&self) -> Vec3 {
        self.route.at(self.x)
    }

    /// Metres left until it must stand.
    fn room(&self) -> f32 {
        let [back, front] = self.route.ends();
        let room = if self.way > 0.0 {
            front - self.x
        } else {
            self.x - back
        };
        (room - HALT).max(0.0)
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Raid>()
        .init_resource::<Returning>()
        .init_resource::<KitPrompt>()
        .add_systems(OnEnter(AppState::InGame), saved::resume)
        .add_systems(
            Update,
            engineers::claim
                .in_set(GameplaySet::Input)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            (
                call,
                conduct,
                hurt,
                engineers::mend,
                burn,
                guns::aim,
                guns::shoot,
                guns::flap,
            )
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(|time: Res<Time<Physics>>| !time.is_paused())
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(FixedUpdate, run.run_if(in_state(AppState::InGame)));
}

/// Raises the alarm when a station's clock breaks.
fn call(
    mut broken: MessageReader<ClockBroken>,
    mut raid: ResMut<Raid>,
    mut cleared: ResMut<Cleared>,
    terrain: Res<Terrain>,
    mut rng: ResMut<ShotRng>,
    mut notices: MessageWriter<GameNotice>,
) {
    for ClockBroken(stop) in broken.read() {
        if raid.0.is_some() {
            continue;
        }
        let Some(route) = Route::through(stop, &terrain) else {
            info!("No line at {}: no train", stop.middle);
            continue;
        };
        let [back, front] = route.ends();
        let either = |rng: &mut ShotRng| if rng.next() < 0.5 { 1.0 } else { -1.0 };
        let side = either(&mut rng);
        // Where the railway ends it comes from the only side there is.
        let way = match (back < 0.0, front > 0.0) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => either(&mut rng),
        };
        let x = (-REACH * way).clamp(back, front);
        *cleared = Cleared::track(route.clone(), side, x, way);
        notices.write(GameNotice::Alarm);
        info!("An armoured train is called to {}", stop.middle);
        raid.0 = Some(Run {
            stop: *stop,
            route,
            side,
            facing: way,
            way,
            stage: Stage::Called,
            roused: false,
            met: false,
            clock: 0.0,
            rested: 0.0,
            x,
            speed: FAST,
            braked: false,
        });
    }
}

/// Brings the train on, strikes up when it is shot at, and says when it is
/// over.
#[allow(clippy::too_many_arguments)]
fn conduct(
    time: Res<Time>,
    mut raid: ResMut<Raid>,
    mut cleared: ResMut<Cleared>,
    mut score: ResMut<Score>,
    mut boss: ResMut<BossFight>,
    server: Res<AssetServer>,
    cars: Query<&Transform, With<Car>>,
    wagons: Query<(Entity, &Wagon, Option<&Plated>)>,
    mut armory: ResMut<Armory>,
    mut scrap: ResMut<Scrap>,
    utilities: Res<Utilities>,
    mut rng: ResMut<ShotRng>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let (Some(run), Ok(car)) = (raid.0.as_mut(), cars.single()) else {
        return;
    };
    let before = run.clock;
    run.clock += time.delta_secs();
    let away = run.middle().distance(car.translation);
    let mut over = false;
    match run.stage {
        Stage::Called => {
            if (before..run.clock).contains(&3.0) {
                let far = run.middle();
                cues.write(SoundCue::at(Sfx::TrainWhistle, far).gain(1.0));
            }
            over = run.stop.middle.distance(car.translation) > LEASH;
            if !over && !cleared.blocked() && run.clock > WARNING {
                run.stage = Stage::Running;
                run.clock = 0.0;
                for (index, (kind, ..)) in MAKE_UP.into_iter().enumerate() {
                    let health = kind.health();
                    spawn(
                        &mut commands,
                        &server,
                        run,
                        Wagon::new(index, health),
                        health,
                    );
                }
                cues.write(SoundCue::at(Sfx::TrainWhistle, run.middle()));
            }
        }
        Stage::Running if !wagons.is_empty() => {
            let left: f32 = wagons
                .iter()
                .filter(|(_, wagon, _)| wagon.kind.armed())
                .filter_map(|(.., hull)| Some(hull?.health))
                .sum();
            let whole: f32 = (MAKE_UP.iter())
                .filter(|(kind, ..)| kind.armed())
                .map(|(kind, ..)| kind.health())
                .sum();
            if run.roused {
                boss.0 = Some((Boss::Legion, left / whole));
                if score.0 != Movement::Legion {
                    score.0 = Movement::Legion;
                    cues.write(SoundCue::at(Sfx::TrainWhistle, run.middle()));
                }
            }
            // Braking for the end of the railway.
            if !run.braked && run.room() < 130.0 {
                run.braked = true;
                cues.write(SoundCue::at(Sfx::TrainBrake, run.middle()));
            }
            if (wagons.iter()).all(|(_, wagon, _)| wagon.broken || !wagon.kind.armed()) {
                run.stage = Stage::Won;
                score.0 = Movement::Calm;
                boss.0 = None;
                cues.write(SoundCue::flat(Sfx::ScoreWon));
                scrap.0 += SCRAP.1;
                notices.write(GameNotice::Salvaged { scrap: SCRAP.1 });
                for _ in 0..2 {
                    let found = Upgrade::drawn((rng.next() * 1.0e6) as u32);
                    armory.stash.push(found);
                    notices.write(GameNotice::Found(found));
                }
                if !utilities.owns(Utility::RepairKit) {
                    notices.write(GameNotice::Disarmed);
                }
                info!("The armoured train is beaten");
            }
            run.met |= away < NEAR || run.clock > ARRIVAL;
            over = run.met && away > LEASH;
        }
        Stage::Running => {}
        Stage::Won => over = away > LEASH,
    }
    if over {
        if run.stage == Stage::Running && run.roused {
            score.0 = Movement::Calm;
            boss.0 = None;
        }
        for (wagon, ..) in &wagons {
            commands.entity(wagon).despawn();
        }
        cleared.lift();
        raid.0 = None;
    }
}

fn spawn(commands: &mut Commands, server: &AssetServer, run: &Run, wagon: Wagon, health: f32) {
    let (kind, broken) = (wagon.kind, wagon.broken);
    let (at, rotation) = run.pose(&wagon);
    let size = kind.size();
    let scene = GltfAssetLabel::Scene(0).from_asset(kind.model());
    let mut root = commands.spawn((
        Name::new("Armoured wagon"),
        wagon,
        Transform::from_translation(at).with_rotation(rotation),
        Visibility::default(),
        RigidBody::Kinematic,
        BlastArmour(BLAST),
        // Solid like the ground, but found by beams and blasts as a prop is.
        CollisionLayers::new([GameLayer::Ground, GameLayer::Prop], LayerMask::ALL),
        Collider::compound(vec![(
            Vec3::Y * (size.y / 2.0 + 0.1),
            Quat::IDENTITY,
            Collider::cuboid(size.x, size.y, size.z),
        )]),
        TransformInterpolation,
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
    if !broken {
        root.insert(Plated { health });
    }
    if kind == Kind::Engine && !broken {
        root.insert(steaming());
    }
    root.with_children(|root| {
        root.spawn((
            guns::Look,
            WorldAssetRoot(server.load(scene)),
            Transform::default(),
        ))
        .observe(guns::fit);
    });
}

/// The sound of the engine under steam.
fn steaming() -> Drone {
    Drone {
        sfx: Sfx::EngineSteam,
        reach: 45.0,
        speed: 1.0,
        level: 1.0,
    }
}

/// Takes the train on: down the railway while it can, and back from its end.
fn run(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut raid: ResMut<Raid>,
    mut wagons: Query<(
        &Wagon,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
    )>,
) {
    let dt = time.delta_secs();
    let Some(run) = raid.0.as_mut().filter(|run| run.stage != Stage::Called) else {
        return;
    };
    if dt <= 0.0 || physics.is_paused() || wagons.is_empty() {
        return;
    }
    let drawn = (wagons.iter()).any(|(wagon, ..)| wagon.kind == Kind::Engine && !wagon.broken);
    let room = run.room();
    let most = if run.roused {
        FIGHTING
    } else {
        // Slow by the time it is at the platforms.
        let before = (-run.x * run.way - PLATFORMS).max(0.0);
        let there = run.x * run.way < PLATFORMS;
        let slow = (SLOW * SLOW + 2.0 * PULL * before).sqrt();
        if there { slow.min(FAST) } else { FAST }
    };
    let wanted = if drawn && run.stage != Stage::Won {
        (2.0 * PULL * room).sqrt().min(most)
    } else {
        0.0
    };
    run.speed += (wanted - run.speed).clamp(-1.6 * PULL * dt, PULL * dt);
    run.x += run.speed * run.way * dt;
    if drawn && run.stage != Stage::Won && room < 1.0 {
        run.rested += dt;
        if run.rested > REST {
            run.way = -run.way;
            run.rested = 0.0;
            run.speed = 0.0;
            run.braked = false;
        }
    }
    for (wagon, mut position, mut rotation, mut velocity, mut spin) in &mut wagons {
        let to = run.pose(wagon);
        trains::shove(
            to,
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );
    }
}

/// Takes weapon damage off the wagons, and breaks them.
#[allow(clippy::too_many_arguments)]
fn hurt(
    mut damage: MessageReader<PlatedDamage>,
    mut raid: ResMut<Raid>,
    mut wagons: Query<(&mut Wagon, &mut Plated, &GlobalTransform)>,
    vents: Query<&guns::Flap>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut shake: ResMut<CameraShake>,
    mut scrap: ResMut<Scrap>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    for hit in damage.read() {
        let Ok((mut wagon, mut hull, place)) = wagons.get_mut(hit.body) else {
            continue;
        };
        if wagon.broken {
            continue;
        }
        if let Some(run) = raid.0.as_mut() {
            run.roused = true;
        }
        let bared = wagon.kind == Kind::Engine && vents.iter().any(guns::Flap::bares);
        hull.health -= hit.amount * if bared { BARED } else { 1.0 };
        if hull.health > 0.0 {
            continue;
        }
        wagon.broken = true;
        wagon.mended = 0.0;
        if !wagon.paid {
            wagon.paid = true;
            scrap.0 += SCRAP.0;
        }
        shake.add(0.5);
        let at = place.translation();
        cues.write(SoundCue::at(Sfx::TrainBlown, at));
        let long = wagon.kind.size().z;
        for along in [-0.3, 0.25] {
            let at = place.transform_point(Vec3::new(0.0, 2.2, long * along));
            explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 4.5);
        }
        commands.entity(hit.body).remove::<(Plated, Drone)>();
    }
}

/// Smoke from the engine, and fire on what is broken.
fn burn(
    time: Res<Time>,
    mut particles: ResMut<Particles>,
    mut wagons: Query<(
        &mut Wagon,
        Option<&Plated>,
        &GlobalTransform,
        &LinearVelocity,
    )>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (mut wagon, hull, place, velocity) in &mut wagons {
        let left = hull.map_or(0.0, |hull| hull.health / wagon.kind.health());
        if wagon.kind == Kind::Engine && !wagon.broken {
            let chimney = place.transform_point(Vec3::new(0.0, 4.2, -5.6));
            particles::failing_engine(&mut particles, chimney, velocity.0, 0.8, dt);
        }
        wagon.smoke -= dt;
        if left > 0.45 || wagon.smoke > 0.0 {
            continue;
        }
        wagon.smoke = 0.14;
        let long = wagon.kind.size().z;
        let spots: &[f32] = if wagon.broken { &[-0.28, 0.22] } else { &[0.1] };
        for along in spots {
            let at = place.transform_point(Vec3::new(0.0, wagon.kind.size().y, long * along));
            commands.burst(move |p| particles::flames(p, at, 1.3));
        }
    }
}
