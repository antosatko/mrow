//! The transmitter: radio masts give up its pieces, one each, and every one
//! taken brings light raiders. Whole, it is a utility
//! (`Utility::Transmitter`) that calls a helicopter (`hunters/heli.rs`): one
//! that hunts the player until it has been shot down, and from then on one
//! that fights for them. `Transmitter` is saved with the game.

use std::{collections::BTreeSet, str::SplitWhitespace};

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameMode, GameplaySet,
    audio::{Sfx, SoundCue},
    bosses::BossFight,
    car::{Car, DrivePhysics},
    controls::{ActionInput, InputAction},
    enemies::EnemyOrders,
    hunters::{Caller, Hunter},
    mode::with_enemies,
    notifications::GameNotice,
    terrain::{LandmarkKind, Terrain},
    ui_stack::UiStack,
    utilities::{Utilities, Utility, UtilityUsed},
};

/// Pieces it takes, and seconds between two calls.
pub const PIECES: usize = 3;
pub(crate) const RECHARGE: f32 = 120.0;
/// How near a mast's middle the car must be (m), and how slow (m/s).
const REACH: f32 = 11.0;
const SLOW: f32 = 4.0;
/// Raiders the first piece brings; every further one brings one more.
const RAIDERS: usize = 2;

/// How far the player has come with it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Transmitter {
    /// The masts whose piece is taken, by their middle in whole metres.
    pub(crate) masts: BTreeSet<(i32, i32)>,
    /// The helicopter it called has been shot down, so the next is a friend.
    pub(crate) won: bool,
    /// Seconds until it can call again.
    pub(crate) wait: f32,
    /// Nothing in the sky keeps it from calling. Not saved.
    pub(crate) clear: bool,
}

impl Transmitter {
    /// Its charge as a utility, from 0 to 1.
    pub(crate) fn charge(&self) -> f32 {
        (1.0 - self.wait / RECHARGE).clamp(0.0, 1.0)
    }

    /// Its lines in a save. The wait counts only once the fight is won: with
    /// the fight lost or left by loading a save, it can be called again.
    pub(crate) fn text(&self) -> String {
        let masts: String = (self.masts.iter())
            .map(|(x, z)| format!("mast {x} {z}\n"))
            .collect();
        if self.won {
            format!("{masts}ally {}\n", self.wait)
        } else {
            masts
        }
    }

    pub(crate) fn parse_mast(&mut self, parts: &mut SplitWhitespace) -> Option<()> {
        let mast = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        self.masts.insert(mast);
        Some(())
    }

    pub(crate) fn parse_ally(&mut self, parts: &mut SplitWhitespace) -> Option<()> {
        self.won = true;
        let wait: f32 = parts.next()?.parse().ok()?;
        self.wait = if wait.is_finite() {
            wait.clamp(0.0, RECHARGE)
        } else {
            0.0
        };
        Some(())
    }
}

/// What the interact key would do at the radio mast the car is at.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MastPrompt {
    #[default]
    None,
    Take,
    /// Its piece is taken.
    Bare,
}

pub(crate) fn plugin(app: &mut App) {
    let running = |time: Res<Time<Physics>>| !time.is_paused();
    app.init_resource::<Transmitter>()
        .init_resource::<MastPrompt>()
        .add_systems(
            OnEnter(AppState::InGame),
            |mut prompt: ResMut<MastPrompt>| *prompt = default(),
        )
        .add_systems(
            FixedUpdate,
            recharge
                .before(DrivePhysics)
                .run_if(running)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            Update,
            (
                take.in_set(GameplaySet::Input),
                call.in_set(GameplaySet::Simulation).run_if(running),
            )
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        );
}

/// Takes the piece off the mast the car stands at, which raiders hear of.
#[allow(clippy::too_many_arguments)]
fn take(
    input: ActionInput,
    (ui, mode): (Res<UiStack>, Res<GameMode>),
    terrain: Res<Terrain>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut transmitter: ResMut<Transmitter>,
    mut utilities: ResMut<Utilities>,
    mut orders: ResMut<EnemyOrders>,
    mut prompt: ResMut<MastPrompt>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let whole = utilities.owns(Utility::Transmitter);
    let at = car.translation.xz();
    let cell = (at / LandmarkKind::RadioMast.cell()).floor().as_ivec2();
    let height = &terrain.height;
    let mast = (height.landmarks)
        .in_cell(height, LandmarkKind::RadioMast, cell)
        .filter(|mast| mast.at.distance(at) < REACH && velocity.0.length() < SLOW)
        .filter(|_| mode.has_enemies() && !whole);
    let Some(mast) = mast else {
        prompt.set_if_neq(MastPrompt::None);
        return;
    };
    let key = mast.at.round().as_ivec2();
    let key = (key.x, key.y);
    if transmitter.masts.contains(&key) {
        prompt.set_if_neq(MastPrompt::Bare);
        return;
    }
    prompt.set_if_neq(MastPrompt::Take);
    if !ui.is_empty() || !input.just_pressed(InputAction::Interact) {
        return;
    }
    orders.scouts += RAIDERS + transmitter.masts.len();
    transmitter.masts.insert(key);
    let found = transmitter.masts.len();
    cues.write(SoundCue::at(
        Sfx::Breaker,
        mast.at.extend(mast.ground + 2.0).xzy(),
    ));
    if found < PIECES {
        notices.write(GameNotice::Piece {
            found: found as u32,
            of: PIECES as u32,
        });
    } else {
        utilities.add(Utility::Transmitter);
        notices.write(GameNotice::Transmitter);
    }
    info!("Piece {found} of the transmitter, from the mast at {key:?}");
}

/// Counts down to the next call, and looks whether the sky is clear for it:
/// a foe comes alone, a friend also against another helicopter.
fn recharge(
    time: Res<Time>,
    boss: Res<BossFight>,
    hunters: Query<&Hunter>,
    mut transmitter: ResMut<Transmitter>,
) {
    transmitter.wait = (transmitter.wait - time.delta_secs()).max(0.0);
    transmitter.clear = if transmitter.won {
        !hunters.iter().any(|hunter| hunter.friend)
    } else {
        boss.0.is_none() && !hunters.iter().any(Hunter::flies)
    };
}

fn call(
    mut used: MessageReader<UtilityUsed>,
    mut transmitter: ResMut<Transmitter>,
    mut orders: ResMut<EnemyOrders>,
    mut notices: MessageWriter<GameNotice>,
) {
    if !used.read().any(|used| used.0 == Utility::Transmitter) {
        return;
    }
    transmitter.wait = RECHARGE;
    transmitter.clear = false;
    if transmitter.won {
        orders.called = Some(Caller::Friend);
        notices.write(GameNotice::FriendCalled);
    } else {
        orders.called = Some(Caller::Boss);
        notices.write(GameNotice::Answered);
    }
}
