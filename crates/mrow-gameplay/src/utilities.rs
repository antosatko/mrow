//! Utilities: gadgets bought at farms, one fitted at the front, one at the
//! sides and one on the back of the car. This holds the catalogue, what the player
//! owns and has fitted (`Utilities`, saved with the game), and each slot's
//! charge and whether it is working (`UtilitySlots`). Their pushes on the
//! car live in `utilities/physics.rs`, their looks in `utilities/model.rs`,
//! the repair kit in `utilities/repair.rs`, the winch in
//! `utilities/winch.rs`, and the ones that fight in `weapons/gadgets.rs`.

mod model;
mod physics;
mod repair;
mod winch;

pub(crate) use model::spawn_look;

use std::collections::BTreeSet;

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameMode, GameplaySet,
    audio::{Sfx, SoundCue},
    car::{Car, CarTelemetry, DrivePhysics},
    controls::{ActionInput, InputAction},
    race::Race,
    transmitter::{self, Transmitter},
    ui_stack::UiStack,
};

/// Where a utility goes on the car.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UtilitySlot {
    #[default]
    Front,
    /// The flanks, or all round the car.
    Side,
    Back,
}

impl UtilitySlot {
    pub const COUNT: usize = Self::ALL.len();
    pub const ALL: [Self; 3] = [Self::Front, Self::Side, Self::Back];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// The action that works it.
    pub const fn action(self) -> InputAction {
        match self {
            Self::Front => InputAction::UseFront,
            Self::Side => InputAction::UseSide,
            Self::Back => InputAction::UseBack,
        }
    }
}

/// How a utility is worked. Times are in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Activation {
    /// Always working.
    Passive,
    /// Works while held.
    Hold,
    /// Works while held until its charge runs out after `lasts`, which then
    /// takes `refill` to fill again.
    Burn { lasts: f32, refill: f32 },
    /// A press switches it on or off.
    Toggle,
    /// A press does it once; holds `uses`, each taking `refill` to come
    /// back.
    Press { uses: u8, refill: f32 },
    /// A press starts it for `lasts`, then it takes `refill`.
    Timed { lasts: f32, refill: f32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Utility {
    // Side.
    /// A lifebuoy round the car: soft landings, and it skips over water.
    FloatRing,
    /// A fan under the car that presses it onto the ground, even a wall.
    Suction,
    /// A bubble nothing gets through for a few seconds.
    Shield,
    /// The reactor refills faster.
    Battery,
    /// Throws the car straight up.
    Springs,
    // Front.
    /// Turns the car level in the air, ready to land.
    Gyro,
    /// Shoots down shells, mortar rounds and bombs coming at the car.
    PointDefense,
    /// Ramming hurts enemies, and trees and rocks slow the car less.
    RamPlate,
    /// Throws everything nearby away.
    Pulse,
    /// Wrecks pay more and leave upgrades more often.
    LuckyCat,
    /// Calls a helicopter (`transmitter.rs`).
    Transmitter,
    /// Raiders lose sight of the car (`ships/wake/home.rs` gives it).
    DrownedLamp,
    /// Hooks into things and pulls (`swamp/body.rs` gives it).
    Winch,
    // Back.
    /// The car floats and drives on water.
    Propeller,
    #[default]
    RocketBoost,
    /// A dash where the camera looks.
    RocketBurst,
    /// Drops mines that enemies set off.
    Mines,
    /// Wings that hold the car up in the air.
    Glider,
    /// Mends the car while nobody is after it. The armoured train's.
    RepairKit,
}

impl Utility {
    pub const ALL: [Self; 19] = [
        Self::FloatRing,
        Self::Suction,
        Self::Shield,
        Self::Battery,
        Self::Springs,
        Self::Gyro,
        Self::PointDefense,
        Self::RamPlate,
        Self::Pulse,
        Self::LuckyCat,
        Self::Transmitter,
        Self::DrownedLamp,
        Self::Winch,
        Self::Propeller,
        Self::RocketBoost,
        Self::RocketBurst,
        Self::Mines,
        Self::Glider,
        Self::RepairKit,
    ];

    /// Those shops sell and a new drive can start with.
    pub fn sold() -> impl Iterator<Item = Self> {
        (Self::ALL.into_iter()).filter(|utility| {
            !matches!(
                utility,
                Self::Transmitter | Self::DrownedLamp | Self::Winch | Self::RepairKit
            )
        })
    }

    /// Stable id for strings, save files and the console.
    pub const fn key(self) -> &'static str {
        match self {
            Self::FloatRing => "float-ring",
            Self::Suction => "suction",
            Self::Shield => "shield",
            Self::Battery => "battery",
            Self::Gyro => "gyro",
            Self::PointDefense => "point-defense",
            Self::Springs => "springs",
            Self::RamPlate => "ram-plate",
            Self::Pulse => "pulse",
            Self::LuckyCat => "lucky-cat",
            Self::Transmitter => "transmitter",
            Self::DrownedLamp => "drowned-lamp",
            Self::Winch => "winch",
            Self::Propeller => "propeller",
            Self::RocketBoost => "rocket-boost",
            Self::RocketBurst => "rocket-burst",
            Self::Mines => "mines",
            Self::Glider => "glider",
            Self::RepairKit => "repair-kit",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|utility| utility.key() == key)
    }

    /// Whether it only matters in a fight, so modes without one leave it
    /// out.
    pub const fn fights(self) -> bool {
        matches!(
            self,
            Self::Shield
                | Self::Battery
                | Self::PointDefense
                | Self::RamPlate
                | Self::Pulse
                | Self::LuckyCat
                | Self::Transmitter
                | Self::DrownedLamp
                | Self::Mines
                | Self::RepairKit
        )
    }

    pub const fn slot(self) -> UtilitySlot {
        match self {
            Self::Propeller
            | Self::RocketBoost
            | Self::RocketBurst
            | Self::Mines
            | Self::Glider
            | Self::RepairKit => UtilitySlot::Back,
            Self::FloatRing | Self::Suction | Self::Shield | Self::Battery | Self::Springs => {
                UtilitySlot::Side
            }
            _ => UtilitySlot::Front,
        }
    }

    pub const fn activation(self) -> Activation {
        match self {
            Self::FloatRing
            | Self::Battery
            | Self::Gyro
            | Self::RamPlate
            | Self::LuckyCat
            | Self::Propeller
            | Self::RepairKit => Activation::Passive,
            Self::Suction | Self::Winch | Self::Glider => Activation::Hold,
            Self::PointDefense => Activation::Toggle,
            Self::Shield => Activation::Timed {
                lasts: 5.0,
                refill: 18.0,
            },
            Self::DrownedLamp => Activation::Timed {
                lasts: 8.0,
                refill: 26.0,
            },
            Self::Springs => Activation::Press {
                uses: 1,
                refill: 2.5,
            },
            Self::Pulse => Activation::Press {
                uses: 1,
                refill: 9.0,
            },
            Self::Transmitter => Activation::Press {
                uses: 1,
                refill: transmitter::RECHARGE,
            },
            Self::RocketBoost => Activation::Burn {
                lasts: 3.0,
                refill: 6.0,
            },
            Self::RocketBurst => Activation::Press {
                uses: 2,
                refill: 4.0,
            },
            Self::Mines => Activation::Press {
                uses: 3,
                refill: 4.0,
            },
        }
    }
}

/// The utilities the player owns, and the one fitted in each slot.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Utilities {
    owned: BTreeSet<Utility>,
    fitted: [Option<Utility>; UtilitySlot::COUNT],
}

/// How far raiders see with the drowned lamp burning, as a share.
const HIDDEN: f32 = 0.2;

impl Utilities {
    /// A new run's: just the one picked in the garage.
    pub fn starting(utility: Utility) -> Self {
        let mut utilities = Self::default();
        utilities.add(utility);
        utilities
    }

    /// Adds every utility, with free slots getting the gyro, the float ring
    /// and the rocket boost.
    pub fn own_everything(&mut self) {
        self.add(Utility::Gyro);
        self.add(Utility::FloatRing);
        self.add(Utility::RocketBoost);
        self.owned.extend(Utility::ALL);
    }

    /// Zen mode's set: everything but what is for fighting. What is fitted
    /// stays.
    pub fn own_everything_peaceful(&mut self) {
        self.owned.retain(|utility| !utility.fights());
        for slot in &mut self.fitted {
            *slot = slot.filter(|utility| !utility.fights());
        }
        self.owned
            .extend(Utility::ALL.into_iter().filter(|utility| !utility.fights()));
    }

    pub fn owns(&self, utility: Utility) -> bool {
        self.owned.contains(&utility)
    }

    pub fn owned(&self) -> impl Iterator<Item = Utility> + '_ {
        self.owned.iter().copied()
    }

    pub fn fitted(&self, slot: UtilitySlot) -> Option<Utility> {
        self.fitted[slot.index()]
    }

    pub fn has_fitted(&self, utility: Utility) -> bool {
        self.fitted(utility.slot()) == Some(utility)
    }

    /// Takes a new utility, fitting it if its slot is free.
    pub fn add(&mut self, utility: Utility) {
        self.owned.insert(utility);
        self.fitted[utility.slot().index()].get_or_insert(utility);
    }

    /// Takes a utility a save has, which says apart what is fitted.
    pub(crate) fn own(&mut self, utility: Utility) {
        self.owned.insert(utility);
    }

    /// Fits an owned utility in place of what its slot holds.
    pub fn fit(&mut self, utility: Utility) {
        if self.owns(utility) {
            self.fitted[utility.slot().index()] = Some(utility);
        }
    }
}

/// The utility a new run starts with, picked in the garage.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StarterUtility(pub Utility);

impl StarterUtility {
    /// The pick for `mode`. Modes without fighting replace a utility that
    /// is for it, and the garage keeps the player's own for the others.
    pub fn for_mode(self, mode: GameMode) -> Utility {
        if !mode.has_weapons() && self.0.fights() {
            Utility::RocketBoost
        } else {
            self.0
        }
    }
}

/// What the gun-building window asks of the utilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRequest {
    Fit(Utility),
    Clear(UtilitySlot),
}

#[derive(Resource, Debug, Default)]
pub struct SlotRequests(pub Vec<SlotRequest>);

/// One slot at work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotState {
    /// What this state belongs to; a swapped utility starts over.
    utility: Option<Utility>,
    /// Charge left, from 0 to 1.
    pub charge: f32,
    pub on: bool,
    /// Ran dry while held: it waits for the button to be let go.
    spent: bool,
}

impl Default for SlotState {
    fn default() -> Self {
        Self {
            utility: None,
            charge: 1.0,
            on: false,
            spent: false,
        }
    }
}

impl SlotState {
    /// Moves the slot on by `dt`. Returns whether a press used it.
    fn run(&mut self, utility: Utility, held: bool, pressed: bool, dt: f32) -> bool {
        if self.utility != Some(utility) {
            // One swapped in starts empty, so swapping back and forth does
            // not recharge.
            let charge = if self.utility.is_none() { 1.0 } else { 0.0 };
            *self = Self {
                utility: Some(utility),
                charge,
                ..default()
            };
        }
        match utility.activation() {
            Activation::Passive => {
                self.charge = 1.0;
                self.on = true;
            }
            Activation::Hold => {
                self.charge = 1.0;
                self.on = held;
            }
            Activation::Toggle => {
                self.charge = 1.0;
                self.on ^= pressed;
            }
            Activation::Burn { lasts, refill } => {
                self.spent = held && (self.spent || self.charge <= 0.0);
                self.on = held && !self.spent;
                let change = if self.on { -1.0 / lasts } else { 1.0 / refill };
                self.charge = (self.charge + change * dt).clamp(0.0, 1.0);
            }
            Activation::Timed { lasts, refill } => {
                self.on |= pressed && self.charge >= 1.0;
                let change = if self.on { -1.0 / lasts } else { 1.0 / refill };
                self.charge = (self.charge + change * dt).clamp(0.0, 1.0);
                self.on &= self.charge > 0.0;
            }
            Activation::Press { uses, refill } => {
                let use_cost = 1.0 / f32::from(uses);
                self.charge = (self.charge + use_cost / refill * dt).min(1.0);
                if pressed && self.charge >= use_cost - 1e-3 {
                    self.charge = (self.charge - use_cost).max(0.0);
                    return true;
                }
            }
        }
        false
    }
}

/// All slots at work, for physics, weapons and the HUD.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct UtilitySlots(pub [SlotState; UtilitySlot::COUNT]);

impl UtilitySlots {
    /// How far raiders see the car, as a share of what the weather lets them.
    pub(crate) fn shown(&self) -> f32 {
        if self.working(Utility::DrownedLamp) {
            HIDDEN
        } else {
            1.0
        }
    }

    /// Whether `utility` is fitted and working right now.
    pub fn working(&self, utility: Utility) -> bool {
        let slot = &self.0[utility.slot().index()];
        slot.utility == Some(utility) && slot.on
    }
}

/// A press used `0` once (springs, a dash, a mine, a pulse).
#[derive(Message, Clone, Copy, Debug)]
pub struct UtilityUsed(pub Utility);

/// What the player asks of each slot, written in `Update`. Presses wait for
/// the next fixed step.
#[derive(Resource, Debug, Default)]
struct UtilityControls {
    held: [bool; UtilitySlot::COUNT],
    pressed: [bool; UtilitySlot::COUNT],
}

pub struct UtilitiesPlugin;

impl Plugin for UtilitiesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Utilities>()
            .init_resource::<StarterUtility>()
            .init_resource::<SlotRequests>()
            .init_resource::<UtilitySlots>()
            .init_resource::<UtilityControls>()
            .init_resource::<winch::Winch>()
            .add_message::<UtilityUsed>()
            .add_systems(
                OnEnter(AppState::InGame),
                |mut slots: ResMut<UtilitySlots>,
                 mut controls: ResMut<UtilityControls>,
                 mut winch: ResMut<winch::Winch>| {
                    *winch = default();
                    *slots = default();
                    *controls = default();
                },
            )
            .add_systems(
                Update,
                read_utility_controls
                    .in_set(GameplaySet::Input)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                FixedUpdate,
                (
                    run_slots,
                    physics::push_car,
                    winch::pull,
                    physics::float_car,
                )
                    .chain()
                    .before(DrivePhysics)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    fit_requested,
                    model::build_models,
                    model::animate_models,
                    model::burn_rockets,
                    repair::repair,
                    winch::draw,
                    utility_sounds,
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn read_utility_controls(
    input: ActionInput,
    ui: Res<UiStack>,
    (mode, race): (Res<GameMode>, Res<Race>),
    mut controls: ResMut<UtilityControls>,
    // The click that closed a window does nothing until it is let go.
    mut held_over: Local<[bool; UtilitySlot::COUNT]>,
) {
    if !ui.is_empty() || input.typing() {
        *held_over = [true; UtilitySlot::COUNT];
        *controls = UtilityControls::default();
        return;
    }
    if mode.is_race() && race.waiting() {
        *controls = UtilityControls::default();
        return;
    }
    for slot in UtilitySlot::ALL {
        let index = slot.index();
        let held = input.pressed(slot.action());
        held_over[index] &= held;
        let held = held && !held_over[index];
        controls.pressed[index] |= held && !controls.held[index];
        controls.held[index] = held;
    }
}

fn run_slots(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    utilities: Res<Utilities>,
    telemetry: Res<CarTelemetry>,
    transmitter: Res<Transmitter>,
    mut controls: ResMut<UtilityControls>,
    mut slots: ResMut<UtilitySlots>,
    mut used: MessageWriter<UtilityUsed>,
) {
    if physics.is_paused() {
        return;
    }
    let pressed = std::mem::take(&mut controls.pressed);
    let mut next = *slots;
    for slot in UtilitySlot::ALL {
        let index = slot.index();
        let Some(utility) = utilities.fitted(slot) else {
            // Its charge waits, so taking it off does not fill it.
            next.0[index].on = false;
            continue;
        };
        let ready = match utility {
            // They need something to push against.
            Utility::Springs => telemetry.grounded_wheels >= 2,
            // It charges on its own time, fitted or not.
            Utility::Transmitter => {
                next.0[index] = SlotState {
                    utility: Some(utility),
                    charge: transmitter.charge(),
                    ..default()
                };
                transmitter.clear
            }
            _ => true,
        };
        let pressed = pressed[index] && ready;
        if next.0[index].run(utility, controls.held[index], pressed, time.delta_secs()) {
            used.write(UtilityUsed(utility));
        }
    }
    slots.set_if_neq(next);
}

/// Carries out the gun-building window's pick, also while paused.
fn fit_requested(mut requests: ResMut<SlotRequests>, mut utilities: ResMut<Utilities>) {
    if requests.0.is_empty() {
        return;
    }
    for request in std::mem::take(&mut requests.0) {
        match request {
            SlotRequest::Fit(utility) => utilities.fit(utility),
            SlotRequest::Clear(slot) => utilities.fitted[slot.index()] = None,
        }
    }
}

fn utility_sounds(
    mut commands: Commands,
    mut used: MessageReader<UtilityUsed>,
    slots: Res<UtilitySlots>,
    cars: Query<&Transform, With<Car>>,
    mut before: Local<UtilitySlots>,
) {
    let Ok(car) = cars.single() else {
        used.clear();
        return;
    };
    let at = car.translation;
    for UtilityUsed(utility) in used.read() {
        let (sfx, gain) = match utility {
            Utility::Springs => (Sfx::Springs, 0.9),
            Utility::Mines => (Sfx::Deploy, 0.9),
            Utility::Pulse => (Sfx::Pulse, 1.0),
            Utility::Transmitter => (Sfx::Breaker, 1.0),
            _ => (Sfx::Pulse, 0.6),
        };
        commands.write_message(SoundCue::at(sfx, at).gain(gain));
    }
    for utility in [
        Utility::RocketBoost,
        Utility::Shield,
        Utility::Suction,
        Utility::Glider,
        Utility::DrownedLamp,
    ] {
        if slots.working(utility) && !before.working(utility) {
            commands.write_message(SoundCue::at(Sfx::PowerUp, at).gain(0.9));
        }
    }
    *before = *slots;
}
