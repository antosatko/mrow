//! Turret models and the `Loadout`: the guns the player owns and which is on
//! the car's roof. Each model has fixed behaviour (`weapons/firing.rs`)
//! and its own look (`weapons/model.rs`). The loadout is saved with the
//! game; the garage picks the turret for a new run.

use bevy::prelude::*;

use super::upgrade::{GunBuild, Socket};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TurretKind {
    /// Twin heavy machine guns: tracers, brass, and barrels that overheat.
    #[default]
    MachineGun,
    /// A tank-style gun: one high-explosive shell, heavy recoil.
    Cannon,
    /// A pump-action shotgun fed from a tube of shells.
    Scattergun,
    /// Charges while held and fires a piercing beam on release.
    Railgun,
    /// Lobs shells in a high arc onto the enemy nearest the crosshair.
    Mortar,
}

/// What a turret model does, for firing and for the garage.
#[derive(Clone, Copy, Debug)]
pub struct TurretSpec {
    /// Seconds between shots (for the railgun, the shortest full charge).
    pub interval: f32,
    /// Damage of one projectile (for the railgun, at full charge).
    pub damage: f32,
    /// Projectiles per shot.
    pub pellets: u8,
    /// Muzzle speed in m/s; the railgun's beam is instant. The mortar picks
    /// its charge for the distance, up to this.
    pub muzzle_speed: f32,
    /// Share of gravity its projectiles fall with.
    pub gravity: f32,
    /// Seconds a projectile flies before it is spent.
    pub lifetime: f32,
    /// Blast radius on impact, in metres.
    pub blast: f32,
    /// Spread in degrees, before the vehicle's accuracy.
    pub spread: f32,
    /// Reactor energy one shot costs (the railgun's full charge).
    pub energy: f32,
    /// Impulse the shot pushes the car back with, in N·s.
    pub recoil: f32,
    /// Speed a prop it knocks over flies off with, in m/s.
    pub knockback: f32,
    /// Lowest and highest barrel elevation, in radians.
    pub elevation: (f32, f32),
}

impl TurretKind {
    pub const ALL: [Self; 5] = [
        Self::MachineGun,
        Self::Cannon,
        Self::Scattergun,
        Self::Railgun,
        Self::Mortar,
    ];

    /// Stable id for strings and save files.
    pub const fn key(self) -> &'static str {
        match self {
            Self::MachineGun => "machine-gun",
            Self::Cannon => "cannon",
            Self::Scattergun => "scattergun",
            Self::Railgun => "railgun",
            Self::Mortar => "mortar",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    pub const fn spec(self) -> TurretSpec {
        match self {
            Self::MachineGun => TurretSpec {
                interval: 0.07,
                damage: 12.0,
                pellets: 1,
                muzzle_speed: 480.0,
                gravity: 0.15,
                lifetime: 0.9,
                blast: 0.0,
                spread: 1.0,
                energy: 1.0,
                recoil: 35.0,
                knockback: 8.0,
                elevation: (-0.3, 1.0),
            },
            Self::Cannon => TurretSpec {
                interval: 1.6,
                damage: 110.0,
                pellets: 1,
                muzzle_speed: 260.0,
                gravity: 1.0,
                lifetime: 2.5,
                blast: 7.5,
                spread: 0.2,
                energy: 25.0,
                recoil: 1_800.0,
                knockback: 14.0,
                elevation: (-0.15, 0.6),
            },
            Self::Scattergun => TurretSpec {
                interval: 0.65,
                damage: 11.0,
                pellets: 12,
                muzzle_speed: 300.0,
                gravity: 0.4,
                lifetime: 0.22,
                blast: 0.0,
                spread: 6.0,
                energy: 8.0,
                recoil: 450.0,
                knockback: 16.0,
                elevation: (-0.3, 0.8),
            },
            Self::Railgun => TurretSpec {
                interval: 0.7,
                damage: 280.0,
                pellets: 1,
                muzzle_speed: 0.0,
                gravity: 0.0,
                lifetime: 0.0,
                blast: 4.0,
                spread: 0.0,
                energy: 45.0,
                recoil: 1_600.0,
                knockback: 28.0,
                elevation: (-0.2, 0.7),
            },
            Self::Mortar => TurretSpec {
                interval: 2.0,
                damage: 80.0,
                pellets: 1,
                muzzle_speed: 700.0,
                gravity: 30.0,
                lifetime: 8.0,
                blast: 7.0,
                spread: 0.5,
                energy: 25.0,
                recoil: 500.0,
                knockback: 16.0,
                // Room to keep the tube at its angle on a tilted car.
                elevation: (0.5, 1.56),
            },
        }
    }

    /// The turret's own upgrade sockets. Guns whose shots burst also have a
    /// Blast socket.
    pub const fn sockets(self) -> &'static [Socket] {
        match self {
            Self::MachineGun | Self::Scattergun => {
                &[Socket::Barrel, Socket::Round, Socket::Trail, Socket::Hit]
            }
            Self::Cannon | Self::Railgun | Self::Mortar => &[
                Socket::Barrel,
                Socket::Round,
                Socket::Trail,
                Socket::Hit,
                Socket::Blast,
            ],
        }
    }

    /// Farthest a shot reaches, in metres, for the garage.
    pub fn range(self) -> f32 {
        let spec = self.spec();
        match self {
            Self::Railgun => super::firing::BEAM_RANGE,
            Self::Mortar => {
                let angle = super::firing::MORTAR_ELEVATION;
                spec.muzzle_speed * spec.muzzle_speed * (2.0 * angle).sin() / (9.81 * spec.gravity)
            }
            _ => spec.muzzle_speed * spec.lifetime,
        }
    }
}

/// A turret and the upgrades fitted into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MountedTurret {
    pub kind: TurretKind,
    pub build: GunBuild,
}

impl MountedTurret {
    /// A turret with nothing fitted.
    pub fn new(kind: TurretKind) -> Self {
        Self {
            kind,
            build: GunBuild::new(kind),
        }
    }

    /// Reactor energy one shot costs with its upgrades (a railgun's full
    /// charge, one shell of a salvo).
    pub fn energy_per_shot(&self) -> f32 {
        super::payload::Fitting::of(self.kind, &self.build)
            .spec
            .energy
    }
}

/// The player's guns: the one on the car, first picked in the garage, and
/// those bought since and left aside. Each keeps its own upgrades.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct Loadout {
    pub gun: MountedTurret,
    pub(crate) spare: Vec<MountedTurret>,
}

impl Default for Loadout {
    fn default() -> Self {
        Self::starting(TurretKind::default())
    }
}

impl Loadout {
    /// A new run's loadout: `kind` with nothing fitted.
    pub fn starting(kind: TurretKind) -> Self {
        Self {
            gun: MountedTurret::new(kind),
            spare: Vec::new(),
        }
    }

    pub fn owns(&self, kind: TurretKind) -> bool {
        self.owned().any(|gun| gun.kind == kind)
    }

    /// Every gun, the one on the car first.
    pub fn owned(&self) -> impl Iterator<Item = &MountedTurret> {
        std::iter::once(&self.gun).chain(&self.spare)
    }

    /// Takes a new gun and puts it on the car.
    pub fn add(&mut self, kind: TurretKind) {
        if !self.owns(kind) {
            self.spare.push(MountedTurret::new(kind));
        }
        self.mount(kind);
    }

    /// Puts an owned gun on the car and the one there aside. Returns whether
    /// that changed anything.
    pub fn mount(&mut self, kind: TurretKind) -> bool {
        let Some(index) = self.spare.iter().position(|gun| gun.kind == kind) else {
            return false;
        };
        std::mem::swap(&mut self.gun, &mut self.spare[index]);
        true
    }

    /// The owned gun after the one on the car, in the catalogue's order.
    pub fn next(&self) -> Option<TurretKind> {
        let all = TurretKind::ALL;
        let here = all.iter().position(|kind| *kind == self.gun.kind)?;
        (1..all.len())
            .map(|step| all[(here + step) % all.len()])
            .find(|kind| self.owns(*kind))
    }
}
