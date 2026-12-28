//! Vehicles: the models the player picks in the garage, each with its own
//! range per stat and a budget of upgrade points to spend within those
//! ranges, and the `CarTuning` a build turns into. In Adventure the levels come
//! from the car's parts instead (`parts.rs`). The chosen build is the
//! `VehicleBuild` resource and is saved with the game.

use bevy::prelude::*;

use crate::{
    car::CarTuning,
    parts::{CustomCar, Mounts},
};

/// Stat levels run from 1 to this.
pub const MAX_LEVEL: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stat {
    /// Engine force.
    Power,
    TopSpeed,
    /// Tire friction and sideways grip.
    Grip,
    /// Steering lock and response.
    Handling,
    /// Durability: how much damage the car takes before it is wrecked.
    Armor,
    /// The weapon reactor: the energy every fired card draws on, and how
    /// fast it refills.
    Energy,
    /// Turret traverse speed and accuracy.
    Gunnery,
}

impl Stat {
    /// Whether it changes how the car drives, rather than how it fights.
    pub const fn drives(self) -> bool {
        matches!(
            self,
            Self::Power | Self::TopSpeed | Self::Grip | Self::Handling
        )
    }

    pub const ALL: [Self; 7] = [
        Self::Power,
        Self::TopSpeed,
        Self::Grip,
        Self::Handling,
        Self::Armor,
        Self::Energy,
        Self::Gunnery,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Stable id for strings and save files.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::TopSpeed => "top-speed",
            Self::Grip => "grip",
            Self::Handling => "handling",
            Self::Armor => "armor",
            Self::Energy => "energy",
            Self::Gunnery => "gunnery",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VehicleModel {
    /// Light and nimble with a sharp aim, but fragile.
    #[default]
    Hatchback,
    /// Fast and grippy, a large budget.
    Rally,
    /// Heavy, slow, and very tough.
    Truck,
    /// Light, quick and at home off the road, but it breaks easily.
    Buggy,
}

/// What a model is: its body and the range and cost of every stat.
#[derive(Clone, Copy, Debug)]
pub struct VehicleSpec {
    pub mass: f32,
    pub body_half_size: Vec3,
    /// Half track and half wheelbase; with `wheel_radius`, these match the
    /// model's wheel arches (`VEHICLES` in `tools/blender_vehicles.py`).
    pub axle: Vec2,
    pub wheel_radius: f32,
    /// How far a wheel is drawn moving inward per metre it rises above rest,
    /// so a hard landing tucks it behind the wing instead of through it.
    pub wheel_tuck: f32,
    /// How much of the hold loose ground and steep slopes take from others
    /// it keeps, and of the drag of soft ground it is spared, from 0 to 1.
    pub off_road: f32,
    pub paint: Color,
    /// Lowest and highest level of each stat, in `Stat::ALL` order. Levels
    /// above the lowest cost one point each.
    pub ranges: [(u8, u8); STAT_COUNT],
    /// Upgrade points to spend.
    pub budget: u8,
    /// Where the gun sits on the roof, in the car's local space (forward is
    /// -Z), as are the mounts below.
    pub gun_mount: Vec3,
    /// Where a utility stands on the hood.
    pub hood_mount: Vec3,
    /// The middle of the tail's face, where a utility hangs behind.
    pub back_mount: Vec3,
}

/// Number of stats in `Stat::ALL`.
pub const STAT_COUNT: usize = Stat::ALL.len();

impl VehicleModel {
    pub const ALL: [Self; 4] = [Self::Hatchback, Self::Rally, Self::Truck, Self::Buggy];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Hatchback => "hatchback",
            Self::Rally => "rally",
            Self::Truck => "truck",
            Self::Buggy => "buggy",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.key() == key)
    }

    /// Where the gun and utilities go on it.
    pub(crate) fn mounts(self) -> Mounts {
        let spec = self.spec();
        Mounts {
            gun: spec.gun_mount,
            hood: spec.hood_mount,
            back: spec.back_mount,
            half: spec.body_half_size,
            front: spec.body_half_size.z,
        }
    }

    pub fn spec(self) -> VehicleSpec {
        match self {
            Self::Hatchback => VehicleSpec {
                mass: 1050.0,
                body_half_size: Vec3::new(0.85, 0.35, 1.9),
                axle: Vec2::new(0.73, 1.16),
                wheel_radius: 0.31,
                wheel_tuck: 0.5,
                off_road: 0.0,
                paint: Color::srgb(0.78, 0.16, 0.12),
                ranges: [(3, 8), (4, 8), (4, 8), (6, 10), (2, 6), (3, 8), (5, 10)],
                budget: 17,
                // Roof and hatch.
                gun_mount: Vec3::new(0.0, 0.76, 0.2),
                hood_mount: Vec3::new(0.0, 0.13, -1.4),
                back_mount: Vec3::new(0.0, 0.0, 1.9),
            },
            Self::Rally => VehicleSpec {
                mass: 1250.0,
                body_half_size: Vec3::new(0.92, 0.36, 2.1),
                axle: Vec2::new(0.87, 1.18),
                wheel_radius: 0.32,
                wheel_tuck: 0.5,
                off_road: 0.0,
                paint: Color::srgb(0.12, 0.35, 0.78),
                ranges: [(4, 10), (4, 10), (4, 9), (3, 8), (2, 6), (3, 7), (3, 8)],
                budget: 19,
                // Roof and boot lid.
                gun_mount: Vec3::new(0.0, 0.77, 0.25),
                hood_mount: Vec3::new(0.0, 0.13, -1.6),
                back_mount: Vec3::new(0.0, 0.0, 2.1),
            },
            Self::Truck => VehicleSpec {
                mass: 2100.0,
                body_half_size: Vec3::new(1.05, 0.5, 2.5),
                axle: Vec2::new(0.92, 1.6),
                wheel_radius: 0.38,
                wheel_tuck: 0.0,
                off_road: 0.0,
                paint: Color::srgb(0.85, 0.62, 0.12),
                ranges: [(3, 7), (1, 5), (2, 6), (1, 4), (6, 10), (5, 10), (1, 6)],
                budget: 16,
                // Cab roof and load bed.
                gun_mount: Vec3::new(0.0, 0.91, 0.25),
                hood_mount: Vec3::new(0.0, 0.35, -1.95),
                back_mount: Vec3::new(0.0, 0.1, 2.5),
            },
            Self::Buggy => VehicleSpec {
                mass: 720.0,
                body_half_size: Vec3::new(0.7, 0.33, 1.7),
                axle: Vec2::new(0.86, 1.22),
                wheel_radius: 0.4,
                // Nothing stands over the wheels.
                wheel_tuck: 0.0,
                off_road: 0.5,
                paint: Color::srgb(0.03, 0.4, 0.42),
                ranges: [(6, 10), (5, 9), (4, 8), (5, 9), (1, 3), (2, 6), (3, 7)],
                budget: 16,
                // Plate on the cage and carrier behind the engine.
                gun_mount: Vec3::new(0.0, 0.8, 0.12),
                hood_mount: Vec3::new(0.0, 0.15, -1.08),
                back_mount: Vec3::new(0.0, 0.0, 1.55),
            },
        }
    }
}

/// The player's chosen vehicle and the level of every stat.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleBuild {
    pub model: VehicleModel,
    /// Follow from `custom` where there is one.
    pub levels: [u8; STAT_COUNT],
    /// What the car is put together from, on the hatchback's chassis; none
    /// for a whole model. Set it with `refitted`.
    pub custom: Option<CustomCar>,
}

impl Default for VehicleBuild {
    fn default() -> Self {
        Self::stock(VehicleModel::default())
    }
}

impl VehicleBuild {
    /// A model with its budget spread over the stats as evenly as the ranges
    /// allow.
    pub fn stock(model: VehicleModel) -> Self {
        let spec = model.spec();
        let mut build = Self {
            model,
            levels: spec.ranges.map(|(low, _)| low),
            custom: None,
        };
        'spend: loop {
            let mut spent_any = false;
            for stat in Stat::ALL {
                if build.remaining() == 0 {
                    break 'spend;
                }
                spent_any |= build.adjust(stat, 1);
            }
            if !spent_any {
                break;
            }
        }
        build
    }

    /// A car put together from parts.
    pub fn refitted(custom: CustomCar) -> Self {
        Self {
            model: VehicleModel::Hatchback,
            levels: custom.levels(),
            custom: Some(custom),
        }
    }

    /// Where the gun and utilities go on it.
    pub(crate) fn mounts(&self) -> Mounts {
        self.custom
            .as_ref()
            .map_or_else(|| self.model.mounts(), CustomCar::mounts)
    }

    pub fn level(&self, stat: Stat) -> u8 {
        self.levels[stat.index()]
    }

    /// Points spent above the model's lowest levels.
    pub fn spent(&self) -> u8 {
        let spec = self.model.spec();
        Stat::ALL
            .into_iter()
            .map(|stat| self.level(stat) - spec.ranges[stat.index()].0)
            .sum()
    }

    pub fn remaining(&self) -> u8 {
        self.model.spec().budget.saturating_sub(self.spent())
    }

    /// Raises (`delta > 0`) or lowers a stat by one level if the range and
    /// budget allow. Returns whether it changed.
    pub fn adjust(&mut self, stat: Stat, delta: i8) -> bool {
        if self.custom.is_some() {
            return false;
        }
        let (low, high) = self.model.spec().ranges[stat.index()];
        let level = self.level(stat);
        let next = if delta > 0 {
            if level >= high || self.remaining() == 0 {
                return false;
            }
            level + 1
        } else {
            if level <= low {
                return false;
            }
            level - 1
        };
        self.levels[stat.index()] = next;
        true
    }

    /// The build with every level forced into its model's range and the
    /// budget, as after reading a save written by another version.
    pub fn sanitized(mut self) -> Self {
        if let Some(custom) = self.custom {
            return Self::refitted(custom);
        }
        let spec = self.model.spec();
        for stat in Stat::ALL {
            let (low, high) = spec.ranges[stat.index()];
            self.levels[stat.index()] = self.levels[stat.index()].clamp(low, high);
        }
        while self.spent() > spec.budget {
            let Some(stat) = Stat::ALL
                .into_iter()
                .rev()
                .find(|stat| self.level(*stat) > spec.ranges[stat.index()].0)
            else {
                break;
            };
            self.levels[stat.index()] -= 1;
        }
        self
    }

    /// `0..=1` position of a stat's level on the full 1..=MAX_LEVEL scale.
    pub fn share(&self, stat: Stat) -> f32 {
        f32::from(self.level(stat) - 1) / f32::from(MAX_LEVEL - 1)
    }

    /// Zen mode's build: every stat at the top level, whatever the model's
    /// ranges and budget.
    pub fn maxed(self) -> Self {
        Self {
            levels: [MAX_LEVEL; STAT_COUNT],
            ..self
        }
    }

    /// The car this build drives like.
    pub fn tuning(&self) -> CarTuning {
        let spec = self.model.spec();
        let lerp = |stat: Stat, low: f32, high: f32| low + (high - low) * self.share(stat);
        // Engines scale with mass up to that of an ordinary car. A heavier
        // one gets only part of what it would need to keep up, and its tyres
        // hold less for their load. What parts add is dead weight, which only
        // springs and brakes are made for.
        let heavy = (spec.mass / 1200.0).max(1.0);
        let power_scale = spec.mass / 1200.0 / heavy.sqrt();
        let tyres = 1.0 - (heavy - 1.0) * 0.12;
        let mass = spec.mass + self.custom.map_or(0.0, |custom| custom.extra_mass());
        let mass_scale = mass / 1200.0;
        let off_road = self
            .custom
            .map_or(spec.off_road, |custom| custom.off_road());
        let base = CarTuning::default();
        CarTuning {
            mass,
            body_half_size: spec.body_half_size,
            axle: spec.axle,
            wheel_radius: spec.wheel_radius,
            spring: base.spring * mass_scale,
            damper: base.damper * mass_scale,
            engine_force: lerp(Stat::Power, 4_500.0, 11_000.0) * power_scale,
            reverse_force: base.reverse_force * power_scale,
            brake_force: base.brake_force * mass_scale,
            top_speed: lerp(Stat::TopSpeed, 28.0, 62.0),
            friction: lerp(Stat::Grip, 1.2, 2.05) * tyres,
            rear_grip: lerp(Stat::Grip, 0.85, 1.0),
            steering: lerp(Stat::Handling, 0.95, 1.35),
            durability: lerp(Stat::Armor, 60.0, 320.0),
            downforce: base.downforce * mass_scale,
            slope_grip: base.slope_grip.lerp(CarTuning::ZEN_SLOPE_GRIP, off_road),
            off_road,
            ..base
        }
    }

    /// What the build gives the weapons: the reactor and the turrets' aim.
    pub fn weapon_tuning(&self) -> WeaponTuning {
        let lerp = |stat: Stat, low: f32, high: f32| low + (high - low) * self.share(stat);
        WeaponTuning {
            energy: lerp(Stat::Energy, 60.0, 260.0),
            recharge: lerp(Stat::Energy, 18.0, 70.0),
            traverse: lerp(Stat::Gunnery, 1.6, 6.0),
            accuracy: lerp(Stat::Gunnery, 1.6, 0.5),
        }
    }
}

/// The vehicle's side of the weapons, from the Energy and Gunnery stats.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WeaponTuning {
    /// Size of the reactor's energy pool.
    pub energy: f32,
    /// Energy the reactor refills per second.
    pub recharge: f32,
    /// How fast turrets turn toward the aim, in radians per second.
    pub traverse: f32,
    /// Multiplier on every shot's spread.
    pub accuracy: f32,
}

impl Default for WeaponTuning {
    fn default() -> Self {
        VehicleBuild::default().weapon_tuning()
    }
}
