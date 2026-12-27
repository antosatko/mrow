//! The event under a gathering of fireflies, in Adventure only. A ghost's
//! wreck lies in the mud there, and turrets hidden around it
//! (`swamp/turrets.rs`) hook the car that comes to look (`swamp/cables.rs`).
//! Then the ghost comes (`swamp/ghost.rs`) and asks for help
//! (`swamp/talk.rs`): the parts it lost (`swamp/quest.rs`) and revenge on the
//! raider who has its engine (`swamp/grudge.rs`). It can also be scared off,
//! fought, or robbed (`swamp/body.rs`). Once free it looks after the player
//! by night (`swamp/blessing.rs`). This file owns which act is on (`Event`);
//! what a save keeps is in `swamp/story.rs`.

pub(crate) mod blessing;
mod body;
mod cables;
mod ghost;
mod grudge;
mod music;
mod quest;
mod story;
mod talk;
mod turrets;

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    bosses::PlatedDamage,
    car::{Car, DrivePhysics},
    fireflies::Gathering,
    mode::{racing, with_enemies},
    notifications::GameNotice,
    terrain::Terrain,
    weather::Weather,
};

pub(crate) use blessing::Blessing;
pub use body::BodyPrompt;
pub(crate) use ghost::GhostRun;
pub use story::{Ending, Errand, Fate, Grudge, LostPart, Story};
pub use talk::Line;

/// How near the car is when the scene is set, how near it must not be yet so
/// that nothing appears before its eyes, and how far off it is taken down.
const NOTICED: f32 = 300.0;
const UNSEEN: f32 = 45.0;
const LEFT: f32 = 380.0;
/// How far the car may get from the ghost in a fight, or, by whatever
/// means, from the cables, before it is over.
const FLED: f32 = 240.0;
const TORN: f32 = 110.0;
/// How near the middle the hooks fly.
const SPRUNG: f32 = 11.0;
/// How far off the fireflies over an errand still show the way back.
const BEACON: f32 = 650.0;

/// What goes on around the wreck.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Act {
    #[default]
    Quiet,
    /// The turrets lie in wait.
    Lurking,
    /// They have hooked the car, and the ghost is on its way.
    Hooked,
    /// It has asked for help and waits for an answer.
    Talking,
    Fighting {
        /// Its body was looted before its eyes.
        angry: bool,
    },
    /// It waits for its parts.
    Errand,
    /// The ghost is gone, and its wreck still there.
    Left,
}

impl Act {
    /// Its id for scripts.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Quiet => "quiet",
            Self::Lurking => "lurking",
            Self::Hooked => "hooked",
            Self::Talking => "talking",
            Self::Fighting { angry: false } => "fighting",
            Self::Fighting { angry: true } => "raging",
            Self::Errand => "errand",
            Self::Left => "left",
        }
    }
}

/// The event as it stands. Not saved: a drive loaded in the middle of it
/// finds the ghost waiting again, or its errand as it was.
#[derive(Resource, Debug, Default)]
pub struct Event {
    act: Act,
    /// Where the body lies.
    spot: Vec3,
    /// Seconds into the act.
    clock: f32,
    /// Cables that hold the car, and how hard it pulls on them, 0 to 1.
    cables: usize,
    strain: f32,
    talk: talk::Talk,
    prompt: BodyPrompt,
    /// Nothing has been looked for yet on this drive, so the scene may be
    /// set right around the car.
    settled: bool,
    /// The ghost has just died or been freed, and lets the fireflies go.
    released: bool,
    /// Where the lost parts lie, and whether the freed ghost is about: for
    /// scripts and the HUD.
    sites: Option<[Vec3; 4]>,
    blessed: bool,
}

impl Event {
    pub fn act(&self) -> Act {
        self.act
    }

    /// Whether cables hold the car, and how hard it pulls on them, 0 to 1.
    pub fn held(&self) -> Option<f32> {
        (self.cables > 0).then_some(self.strain)
    }

    /// What the ghost says just now.
    pub fn line(&self) -> Option<Line> {
        self.talk.line()
    }

    /// Whether it waits for an answer.
    pub fn asks(&self) -> bool {
        self.act == Act::Talking && self.talk.line() == Some(Line::Offer)
    }

    pub fn prompt(&self) -> BodyPrompt {
        self.prompt
    }

    /// Where the parts of the errand lie, by `LostPart`.
    pub fn sites(&self) -> Option<[Vec3; 4]> {
        self.sites
    }

    /// Whether the freed ghost looks after the player just now.
    pub fn blessed(&self) -> bool {
        self.blessed
    }

    fn enter(&mut self, act: Act) {
        info!(
            "The ghost of the swamp: {} -> {}",
            self.act.key(),
            act.key()
        );
        self.act = act;
        self.clock = 0.0;
        self.prompt = BodyPrompt::None;
    }
}

/// What the console asks of the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GhostOrder {
    /// Forget all of it, so that it can begin anew.
    Forget,
    /// Fire the hooks, wherever the car is near the gathering.
    Hook,
    /// Shoot the hook turrets to pieces.
    Free,
    /// Put every lost part into the car.
    Parts,
    /// Put its engine into the car.
    Engine,
    /// Have the ghost as a friend.
    Bless,
}

#[derive(Resource, Debug, Default)]
pub(crate) struct GhostOrders(pub Option<GhostOrder>);

/// Stands or lies about for the event, and goes with it.
#[derive(Component)]
struct Staged;

pub(crate) fn plugin(app: &mut App) {
    let running = |time: Res<Time<Physics>>| !time.is_paused();
    app.add_plugins(ghost::looks)
        .init_resource::<Story>()
        .init_resource::<Event>()
        .init_resource::<GhostOrders>()
        .init_resource::<GhostRun>()
        .init_resource::<Blessing>()
        .init_resource::<quest::Sites>()
        .init_resource::<grudge::Lair>()
        .add_message::<blessing::Spared>()
        .add_systems(OnEnter(AppState::Loading), ghost::load_look)
        .add_systems(
            OnEnter(AppState::InGame),
            (
                |mut event: ResMut<Event>, mut orders: ResMut<GhostOrders>| {
                    *event = default();
                    *orders = default();
                },
                blessing::reset,
                quest::reset,
                grudge::reset,
            ),
        )
        .add_systems(
            FixedUpdate,
            (cables::pull, ghost::glide)
                .before(DrivePhysics)
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            FixedUpdate,
            ghost::race
                .run_if(racing)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            ghost::show
                .in_set(GameplaySet::Simulation)
                .run_if(running)
                .run_if(racing)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            (talk::answer, body::loot)
                .in_set(GameplaySet::Input)
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            (
                (obey, direct, set_scene).chain(),
                (turrets::hurt, turrets::aim, cables::fly, cables::draw).chain(),
                (ghost::come, ghost::act, ghost::hurt, ghost::show).chain(),
                talk::speak,
                (quest::seek, quest::place, quest::gather, quest::hand_over).chain(),
                (grudge::seek, grudge::drop, grudge::take).chain(),
                (blessing::bless, blessing::spare).chain(),
                music::play,
            )
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(running)
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        );
}

fn obey(
    mut orders: ResMut<GhostOrders>,
    mut story: ResMut<Story>,
    mut event: ResMut<Event>,
    turrets: Query<Entity, With<turrets::HookTurret>>,
    mut damage: MessageWriter<PlatedDamage>,
) {
    let Some(order) = orders.0.take() else {
        return;
    };
    match order {
        GhostOrder::Forget => {
            *story = default();
            event.enter(Act::Quiet);
            event.settled = false;
        }
        GhostOrder::Hook if event.act == Act::Lurking => event.enter(Act::Hooked),
        GhostOrder::Hook => {}
        GhostOrder::Free => {
            damage.write_batch(turrets.iter().map(|body| PlatedDamage {
                body,
                part: body,
                amount: 1.0e4,
            }));
        }
        GhostOrder::Parts => {
            if let Some(errand) = &mut story.errand {
                for part in &mut errand.parts {
                    if *part == Fate::Lost {
                        *part = Fate::Carried;
                    }
                }
            }
        }
        GhostOrder::Engine => {
            if let Some(errand) = &mut story.errand {
                errand.parts = [Fate::Returned; 4];
                errand.grudge = Grudge::Carried;
            }
        }
        GhostOrder::Bless => {
            *story = Story {
                ending: Some(Ending::Helped),
                ..default()
            };
            event.released = event.act != Act::Quiet;
            event.enter(Act::Quiet);
        }
    }
}

/// Moves on from one act to the next as the car comes and goes, and as the
/// turrets are shot.
#[allow(clippy::too_many_arguments)]
fn direct(
    time: Res<Time>,
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    cars: Query<&Transform, With<Car>>,
    turrets: Query<&Transform, With<turrets::HookTurret>>,
    mut gathering: ResMut<Gathering>,
    mut story: ResMut<Story>,
    mut event: ResMut<Event>,
    (sites, blessing): (Res<quest::Sites>, Res<Blessing>),
    mut notices: MessageWriter<GameNotice>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    event.sites = story.errand.and(sites.found());
    event.blessed = blessing.on();
    let car = car.translation;
    let tonight = weather.tonight();
    let event = event.into_inner();
    event.clock += time.delta_secs();
    let away = car.xz().distance(event.spot.xz());
    if std::mem::take(&mut event.released) {
        gathering.release(event.spot, tonight);
    } else if !event.settled
        && story.ending == Some(Ending::Beaten)
        && let Some(grave) = story.grave
    {
        gathering.shun(grave.spot, grave.night);
    }
    if let Some(errand) = &story.errand
        && errand.spot.distance(car) < BEACON
    {
        gathering.keep(&terrain, errand.spot);
    }
    match event.act {
        Act::Quiet => {
            let near = |spot: &Vec3| spot.xz().distance(car.xz()) < NOTICED;
            let settled = std::mem::replace(&mut event.settled, true);
            if let Some(errand) = story.errand {
                if near(&errand.spot) {
                    event.spot = errand.spot;
                    event.enter(Act::Errand);
                }
            } else if let Some(spot) = story.open_grave(tonight).filter(near) {
                event.spot = spot;
                event.enter(Act::Left);
            } else if let Some(spot) = gathering.spot().filter(near)
                && story.waits(spot, tonight)
                && gathering.drawn() > 0.5
                && (!settled || spot.xz().distance(car.xz()) > UNSEEN)
            {
                event.spot = spot;
                event.enter(Act::Lurking);
            } else if gathering.spot().is_none() || gathering.drawn() <= 0.5 {
                // Until they have gathered, nothing has been seen.
                event.settled = settled;
            }
        }
        Act::Lurking => {
            let bumped = (turrets.iter()).any(|turret| turret.translation.distance(car) < 4.5);
            if gathering
                .spot()
                .is_none_or(|spot| spot.distance(event.spot) > 1.0)
                || away > LEFT
            {
                event.enter(Act::Quiet);
            } else if event.clock > 0.5 && turrets.is_empty() {
                scare(event, &mut story, tonight);
                notices.write(GameNotice::GhostFled);
            } else if event.clock > 0.5 && (away < SPRUNG || bumped) {
                event.enter(Act::Hooked);
            }
        }
        Act::Hooked | Act::Talking => {
            gathering.keep(&terrain, event.spot);
            if away > TORN {
                event.enter(Act::Quiet);
            } else if turrets.is_empty() {
                scare(event, &mut story, tonight);
                event.talk.say(&[Line::Scared]);
            }
        }
        Act::Fighting { .. } => {
            gathering.keep(&terrain, event.spot);
            if away > FLED {
                event.talk.say(&[Line::Fled]);
                event.enter(Act::Quiet);
            }
        }
        Act::Errand => {
            if away > LEFT || story.errand.is_none() {
                event.enter(Act::Quiet);
            }
        }
        Act::Left => {
            if away > LEFT {
                event.enter(Act::Quiet);
            }
        }
    }
}

/// The ghost gives up for tonight and leaves its body behind.
fn scare(event: &mut Event, story: &mut Story, tonight: u32) {
    story.grave = Some(story::Grave {
        spot: event.spot,
        night: tonight,
    });
    event.enter(Act::Left);
}

/// Puts up what the act needs, and takes everything down once it is over.
fn set_scene(
    mut commands: Commands,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    event: Res<Event>,
    staged: Query<Entity, With<Staged>>,
    wrecks: Query<(), With<body::Wreck>>,
    mut before: Local<Act>,
) {
    if *before == event.act {
        return;
    }
    let was = std::mem::replace(&mut *before, event.act);
    if event.act == Act::Quiet {
        for entity in &staged {
            commands.entity(entity).try_despawn();
        }
        return;
    }
    if wrecks.is_empty() || was == Act::Quiet {
        body::lay(&mut commands, &server, &terrain.height, event.spot);
    }
    if event.act == Act::Lurking {
        turrets::lay(&mut commands, &server, &terrain.height, event.spot);
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::System;

    use super::*;

    /// Bevy reports conflicting queries (B0001) only as a system starts,
    /// which for these is deep into the event.
    fn check<M>(system: impl IntoSystem<(), (), M>) {
        IntoSystem::into_system(system).initialize(&mut World::new());
    }

    #[test]
    fn queries_do_not_conflict() {
        check(cables::pull);
        check(cables::fly);
        check(cables::draw);
        check(turrets::aim);
        check(turrets::hurt);
        check(ghost::glide);
        check(ghost::come);
        check(ghost::hurt);
        check(ghost::show);
        check(ghost::act);
    }
}
