//! Mounted weapons: the gun on the car's roof, and enemies' turrets, that aim at the
//! crosshair and fire with their model's own behaviour (`weapons/firing.rs`),
//! paid for from the reactor's `WeaponEnergy`. Upgrades from the `Armory`
//! stash are fitted into each turret's socket tree (`weapons/upgrade.rs`)
//! through `BuildRequests`, and change what it fires (`weapons/payload.rs`).
//! Rounds live in `weapons/projectile.rs` and fly in `weapons/flight.rs`;
//! what upgrades do where they land is in `weapons/impact.rs`, fires in
//! `weapons/burn.rs`, the mortar's auto aim in `weapons/mortar.rs`, turret
//! models in `weapons/model.rs`, and flashes,
//! smoke, brass and beams in `weapons/effects.rs` and `weapons/fx.rs`.

mod autoaim;
mod burn;
mod effects;
mod firing;
mod flight;
mod fuel;
mod gadgets;
mod hostile;
mod impact;
mod load;
mod model;
mod mortar;
mod naval;
mod payload;
mod projectile;
mod rail;
pub(crate) mod support;
mod thunder;
mod turret;
mod upgrade;

use std::sync::Arc;

use avian3d::prelude::*;
use bevy::prelude::*;

pub(crate) use effects::{WeaponAssets, explosion};
pub(crate) use firing::PlayerShot;
pub(crate) use hostile::{
    EnemyArmament, EnemyGunner, HostileMine, Shootable, hostile_build, lay_mine, shoot,
};
pub(crate) use model::spawn_display_gun;
pub(crate) use naval::{Bombard, Caliber};
pub(crate) use projectile::ShotRng;
pub use turret::{Loadout, MountedTurret, TurretKind, TurretSpec};
pub use upgrade::{GunBuild, MAX_DEPTH, Socket, SocketNode, SocketPath, Upgrade, WalkedSocket};

use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    camera::GameplayCamera,
    controls::{ActionInput, InputAction},
    layers::GameLayer,
    mode::{GameMode, with_weapons},
    notifications::GameNotice,
    race::Race,
    swamp::Blessing,
    ui_stack::UiStack,
    utilities::{Utility, UtilitySlots},
    vehicle::{VehicleBuild, WeaponTuning},
};
use mrow_core::state::AppState;

/// How far the crosshair looks for something to aim at, in metres.
const AIM_RANGE: f32 = 400.0;
/// The reactor's refill rate with a battery fitted, and what is left of it
/// while the point defense is on.
const BATTERY: f32 = 1.7;
const DEFENSE_DRAW: f32 = 0.4;

/// What the player asks of the weapons this frame, written in `Update`
/// from input.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponControls {
    /// The world point under the crosshair.
    pub aim: Option<Vec3>,
    /// Whether the fire action is held.
    pub fire: bool,
    /// Whether the player aims, which steadies the gun.
    pub steady: bool,
}

/// What a turret's HUD gauge shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GaugeKind {
    /// Machine gun barrel heat.
    Heat,
    /// Overheated and jammed until the barrels cool.
    Jammed,
    /// Railgun charge.
    Charge,
    /// Shells left in the scattergun's tube.
    Shells,
    /// Reloading, filling up to ready.
    Reload,
}

/// One mounted turret's state for the HUD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurretGauge {
    pub kind: GaugeKind,
    /// How full the gauge is, from 0 to 1.
    pub fill: f32,
}

/// The HUD gauge of the player's gun, written by firing.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct GunGauge(pub Option<TurretGauge>);

/// A shot hit a standing prop, for the crosshair's hit marker.
#[derive(Message, Clone, Copy, Debug)]
pub struct WeaponHit {
    /// The hit knocked the prop over.
    pub toppled: bool,
}

/// Upgrades picked up and not fitted to a gun, in the order they came.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Armory {
    pub stash: Vec<Upgrade>,
}

impl Armory {
    /// A new run's stash: a few upgrades every gun can take, enough for a
    /// first build (a barrel, a round, and an explosive hit that opens a
    /// Blast socket for the fire).
    pub fn starter() -> Self {
        Self {
            stash: vec![
                Upgrade::RapidCycle,
                Upgrade::HeavyRounds,
                Upgrade::Explosive,
                Upgrade::Incendiary,
            ],
        }
    }

    /// `count` of every upgrade.
    pub(crate) fn copies(count: usize) -> Self {
        let stash = Upgrade::ALL
            .into_iter()
            .flat_map(|upgrade| std::iter::repeat_n(upgrade, count))
            .collect();
        Self { stash }
    }

    /// How many of `upgrade` are in the stash.
    pub fn count(&self, upgrade: Upgrade) -> usize {
        self.stash.iter().filter(|held| **held == upgrade).count()
    }
}

/// A change to a turret's socket tree, asked for by the gun-building
/// window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildRequest {
    /// Puts another of the player's guns on the car.
    Mount(TurretKind),
    /// Fit one `upgrade` from the stash into the empty socket at `path`.
    Fit { path: SocketPath, upgrade: Upgrade },
    /// Take the upgrade at `path`, and everything below it, back to the
    /// stash.
    Remove { path: SocketPath },
}

/// Build changes for `apply_build_requests` to carry out, in order.
#[derive(Resource, Debug, Default)]
pub struct BuildRequests(pub Vec<BuildRequest>);

/// The reactor's energy, which every shot costs.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WeaponEnergy {
    pub current: f32,
    pub max: f32,
}

impl Default for WeaponEnergy {
    fn default() -> Self {
        let max = WeaponTuning::default().energy;
        Self { current: max, max }
    }
}

impl WeaponEnergy {
    pub fn fraction(&self) -> f32 {
        if self.max <= 0.0 {
            0.0
        } else {
            (self.current / self.max).clamp(0.0, 1.0)
        }
    }

    /// Takes `cost` if there is that much left. A cost over the whole pool
    /// takes a full pool, so a costly build still fires once per refill.
    fn spend(&mut self, cost: f32) -> bool {
        let cost = cost.min(self.max);
        if self.current >= cost {
            self.current -= cost;
            true
        } else {
            false
        }
    }
}

/// A turret and its firing state. It turns about its own Y axis; its
/// `TurretGun` child pitches the barrels.
#[derive(Component, Clone, Debug)]
pub struct Turret {
    pub kind: TurretKind,
    /// An enemy's turret: aimed and fired by its car's `EnemyGunner`,
    /// nerfed (`hostile::nerf`), free of the reactor, and firing `Hostile`
    /// rounds.
    pub hostile: bool,
    /// Its spec as its upgrades leave it.
    spec: TurretSpec,
    /// Turret behaviour its upgrades change.
    extras: payload::TurretExtras,
    /// What its rounds carry.
    effects: Arc<payload::RoundEffects>,
    /// Its coaxial machine gun, if it has one, how
    /// many of its burst are left, and seconds until the next.
    coax: Option<payload::Coax>,
    coax_left: u8,
    coax_timer: f32,
    yaw: f32,
    pitch: f32,
    /// Seconds until it can fire again.
    cooldown: f32,
    /// Machine gun barrel heat, 0 to 1; at 1 the guns jam until cool.
    heat: f32,
    jammed: bool,
    /// Which barrel fires next.
    barrel: u8,
    /// Scattergun shells in the tube, and progress loading the next one.
    shells: u8,
    loading: f32,
    /// Railgun charge, 0 to 1.
    charge: f32,
    /// Whether fire was held last frame (the railgun fires on release).
    held: bool,
    /// Recoil and pump animation, 1 at the shot falling to 0.
    recoil: f32,
    pump: f32,
    /// Muzzle light, 1 at the shot falling to 0.
    flash: f32,
    /// Seconds until the next puff of steam or spark, while jammed or
    /// charging.
    puff: f32,
    /// Shells left in the current salvo, and seconds to the next.
    burst_left: u8,
    burst_timer: f32,
    /// Seconds the railgun's Sweep beam has left, and its power.
    sweep: f32,
    sweep_power: f32,
    /// The shot behind the Sweep beam was fully charged, so the beam
    /// strikes with the gun's On hit and On blast upgrades.
    sweep_full: bool,
}

impl Turret {
    /// Cold and loaded, as at the start of a drive.
    pub(crate) fn rest(&mut self) {
        (self.heat, self.jammed, self.cooldown) = (0.0, false, 0.0);
        (self.shells, self.loading) = (self.extras.tube, 0.0);
        (self.charge, self.sweep) = (0.0, 0.0);
        (self.burst_left, self.coax_left) = (0, 0);
    }

    fn new(mounted: &MountedTurret) -> Self {
        let kind = mounted.kind;
        let fitting = payload::Fitting::of(kind, &mounted.build);
        Self {
            kind,
            hostile: false,
            spec: fitting.spec,
            extras: fitting.extras,
            effects: fitting.effects,
            coax: fitting.coax,
            coax_left: 0,
            coax_timer: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            cooldown: 0.0,
            heat: 0.0,
            jammed: false,
            barrel: 0,
            shells: fitting.extras.tube,
            loading: 0.0,
            charge: 0.0,
            held: false,
            recoil: 0.0,
            pump: 0.0,
            flash: 0.0,
            puff: 0.0,
            burst_left: 0,
            burst_timer: 0.0,
            sweep: 0.0,
            sweep_power: 0.0,
            sweep_full: false,
        }
    }
}

/// The pitching part of a turret, whose -Z is where shots leave.
#[derive(Component, Clone, Debug)]
struct TurretGun {
    /// Muzzle positions in the gun's space, one per barrel.
    muzzles: Vec<Vec3>,
}

pub struct WeaponsPlugin;

impl Plugin for WeaponsPlugin {
    fn build(&self, app: &mut App) {
        let running = |time: Res<Time<Physics>>| !time.is_paused();
        app.init_resource::<Loadout>()
            .init_resource::<Armory>()
            .init_resource::<BuildRequests>()
            .init_resource::<WeaponTuning>()
            .init_resource::<WeaponEnergy>()
            .init_resource::<WeaponControls>()
            .init_resource::<projectile::ShotRng>()
            .init_resource::<GunGauge>()
            .init_resource::<mortar::MortarLock>()
            .init_resource::<autoaim::AutoAim>()
            .add_message::<burn::Kindle>()
            .add_message::<WeaponHit>()
            .add_message::<naval::Bombard>()
            .add_message::<PlayerShot>()
            .add_systems(Startup, (effects::setup_weapon_assets, naval::setup))
            .add_systems(OnEnter(AppState::InGame), arm_vehicle)
            .add_systems(
                Update,
                (
                    (read_weapon_controls, autoaim::auto_aim).chain(),
                    switch_gun,
                )
                    .in_set(GameplaySet::Input)
                    .run_if(with_weapons)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    model::spawn_turrets.run_if(with_weapons),
                    model::spawn_enemy_turrets,
                    apply_build_requests,
                    (refit_turrets, model::mount_coax).chain(),
                    mortar::lock_mortar,
                    (
                        recharge,
                        aim_turrets,
                        firing::fire_turrets,
                        flight::fly_rounds,
                        gadgets::defend_car,
                        (hostile::fly_hostile_rounds, naval::launch, naval::fly).chain(),
                        (
                            gadgets::use_gadgets,
                            gadgets::trigger_mines,
                            hostile::trigger_mines,
                            gadgets::ram_enemies,
                        )
                            .chain(),
                        impact::detonate_charges,
                        (fuel::light_fuses, fuel::blow_up_fuel).chain(),
                        thunder::roll_thunder,
                        burn::burn_fires,
                        effects::age_debris,
                        flight::cull_rounds,
                        effects::cull_debris,
                    )
                        .chain()
                        .run_if(running),
                    (model::animate_parts, mortar::place_mortar_marker),
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Swaps the gun for the next one the player owns, on the move.
fn switch_gun(
    input: ActionInput,
    ui: Res<UiStack>,
    loadout: Res<Loadout>,
    mut requests: ResMut<BuildRequests>,
) {
    if ui.is_empty()
        && input.just_pressed(InputAction::SwitchGun)
        && let Some(next) = loadout.next()
    {
        requests.0.push(BuildRequest::Mount(next));
    }
}

/// Carries out the gun-building window's requests. A fit that pushes a
/// turret's shot cost over the reactor's size raises a notice.
fn apply_build_requests(
    mut requests: ResMut<BuildRequests>,
    mut loadout: ResMut<Loadout>,
    mut armory: ResMut<Armory>,
    tuning: Res<WeaponTuning>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    if requests.0.is_empty() {
        return;
    }
    for request in std::mem::take(&mut requests.0) {
        match request {
            BuildRequest::Mount(kind) => {
                if loadout.mount(kind) {
                    cues.write(SoundCue::flat(Sfx::Deploy).gain(0.7));
                }
            }
            BuildRequest::Fit { path, upgrade } => {
                let Some(index) = armory.stash.iter().position(|held| *held == upgrade) else {
                    continue;
                };
                let turret = &mut loadout.gun;
                let before = turret.energy_per_shot();
                if turret.build.fit(turret.kind, &path, upgrade) {
                    armory.stash.remove(index);
                    let after = turret.energy_per_shot();
                    if after > tuning.energy && before <= tuning.energy {
                        notices.write(GameNotice::OverBudget {
                            energy: after.ceil() as u32,
                            budget: tuning.energy.floor() as u32,
                        });
                    }
                }
            }
            BuildRequest::Remove { path } => {
                let removed = loadout.gun.build.remove(&path);
                armory.stash.extend(removed);
            }
        }
    }
}

/// Gives the gun what its upgrades add up to whenever the loadout
/// changes.
fn refit_turrets(loadout: Res<Loadout>, mut turrets: Query<&mut Turret>) {
    if !loadout.is_changed() {
        return;
    }
    for mut turret in &mut turrets {
        let mounted = &loadout.gun;
        // A swapped gun's old turret is replaced whole (`spawn_turrets`).
        if turret.hostile || turret.kind != mounted.kind {
            continue;
        }
        let fitting = payload::Fitting::of(mounted.kind, &mounted.build);
        turret.spec = fitting.spec;
        turret.extras = fitting.extras;
        turret.shells = turret.shells.min(fitting.extras.tube);
        turret.effects = fitting.effects;
        turret.coax = fitting.coax;
    }
}

/// Sets the weapons up for the vehicle at the start of play, or once it is
/// swapped for another.
pub(crate) fn arm_vehicle(
    build: Res<VehicleBuild>,
    mut tuning: ResMut<WeaponTuning>,
    mut energy: ResMut<WeaponEnergy>,
    mut controls: ResMut<WeaponControls>,
) {
    *tuning = build.weapon_tuning();
    *energy = WeaponEnergy {
        current: tuning.energy,
        max: tuning.energy,
    };
    *controls = WeaponControls::default();
}

fn read_weapon_controls(
    input: ActionInput,
    ui: Res<UiStack>,
    cameras: Query<(&GlobalTransform, &GameplayCamera)>,
    spatial: SpatialQuery,
    (mode, race): (Res<GameMode>, Res<Race>),
    mut controls: ResMut<WeaponControls>,
    // A fire input held since a window was open (the click that closed it)
    // fires nothing until it is released.
    mut held_over: Local<bool>,
) {
    if !ui.is_empty() || input.typing() {
        *held_over = true;
        controls.set_if_neq(WeaponControls::default());
        return;
    }
    let pressed = input.pressed(InputAction::FireMain);
    *held_over &= pressed;
    // Not before a race has started.
    let held = mode.is_race() && race.waiting();
    let fire = pressed && !*held_over && !held;
    let steady = cameras.single().is_ok_and(|(_, camera)| camera.aiming());
    let aim = cameras.single().ok().map(|(camera, _)| {
        let origin = camera.translation();
        let direction = camera.forward();
        let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop]);
        let distance = spatial
            .cast_ray(origin, direction, AIM_RANGE, true, &filter)
            .map_or(AIM_RANGE, |hit| hit.distance);
        origin + direction * distance
    });
    controls.set_if_neq(WeaponControls { aim, fire, steady });
}

/// Refills the reactor: faster with a battery or the ghost's blessing, slower while the point
/// defense draws on it.
fn recharge(
    time: Res<Time>,
    tuning: Res<WeaponTuning>,
    slots: Res<UtilitySlots>,
    blessing: Res<Blessing>,
    mut energy: ResMut<WeaponEnergy>,
) {
    let max = tuning.energy * blessing.boon();
    if energy.max != max {
        energy.max = max;
        energy.current = energy.current.min(max);
    }
    let mut rate = tuning.recharge * blessing.boon();
    if slots.working(Utility::Battery) {
        rate *= BATTERY;
    }
    if slots.working(Utility::PointDefense) {
        rate *= DEFENSE_DRAW;
    }
    if energy.current < energy.max {
        energy.current = (energy.current + rate * time.delta_secs()).min(energy.max);
    }
}

/// Turns every turret toward the crosshair, as fast as Gunnery allows. Guns
/// whose shells fall elevate for the flat ballistic arc; the mortar turns to
/// its locked enemy and stays at its fixed angle.
fn aim_turrets(
    time: Res<Time>,
    controls: Res<WeaponControls>,
    lock: Res<mortar::MortarLock>,
    tuning: Res<WeaponTuning>,
    gunners: Query<&EnemyGunner>,
    mut turrets: Query<(
        &mut Turret,
        &mut Transform,
        &GlobalTransform,
        &Children,
        &ChildOf,
    )>,
    mut guns: Query<&mut Transform, (With<TurretGun>, Without<Turret>)>,
) {
    for (mut turret, mut transform, global, children, parent) in &mut turrets {
        let spec = turret.spec;
        let (aim, traverse) = if turret.hostile {
            let aim = gunners
                .get(parent.parent())
                .ok()
                .and_then(|gunner| gunner.aim);
            (aim, hostile::TRAVERSE)
        } else {
            let locked = lock.0.filter(|_| turret.kind == TurretKind::Mortar);
            let aim = locked.map(|lock| lock.point).or(controls.aim);
            (aim, tuning.traverse)
        };
        let step = traverse * time.delta_secs();
        if let Some(aim) = aim {
            // The wanted barrel direction is worked out level with the
            // world, then turned into the mount's frame, so a tilted car
            // does not skew the shot.
            let mount = global.compute_transform().rotation * transform.rotation.inverse();
            let offset = aim - global.translation();
            let flat = Vec2::new(offset.x, offset.z);
            let distance = flat.length();
            let bearing = flat.normalize_or(Vec2::NEG_Y);
            // The mortar keeps its tube at one angle and picks its charge
            // for the distance instead.
            let elevation = if turret.kind == TurretKind::Mortar {
                firing::MORTAR_ELEVATION
            } else if spec.gravity > 0.0 && spec.muzzle_speed > 0.0 {
                firing::elevation(distance, offset.y, spec.muzzle_speed, spec.gravity)
            } else {
                offset.y.atan2(distance)
            };
            let wanted = Vec3::new(
                bearing.x * elevation.cos(),
                elevation.sin(),
                bearing.y * elevation.cos(),
            );
            let local = mount.inverse() * wanted;
            let yaw = (-local.x).atan2(-local.z);
            let pitch = local
                .y
                .clamp(-1.0, 1.0)
                .asin()
                .clamp(spec.elevation.0, spec.elevation.1);
            let yaw_error = (yaw - turret.yaw + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            turret.yaw += yaw_error.clamp(-step, step);
            turret.pitch += (pitch - turret.pitch).clamp(-step, step);
        } else {
            let rest = 0.0_f32.clamp(spec.elevation.0, spec.elevation.1);
            turret.pitch += (rest - turret.pitch).clamp(-step, step);
        }
        transform.set_if_neq(transform.with_rotation(Quat::from_rotation_y(turret.yaw)));
        for child in children.iter() {
            if let Ok(mut gun) = guns.get_mut(child) {
                let rotation = Quat::from_rotation_x(turret.pitch);
                if gun.rotation != rotation {
                    gun.rotation = rotation;
                }
            }
        }
    }
}
