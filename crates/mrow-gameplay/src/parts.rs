//! Car parts: what the Adventure car is put together from (`CustomCar`), what
//! the parts add up to, and the request to refit the car being driven. The
//! parts themselves are listed in `parts/catalogue.rs`, paint lives in
//! `parts/paint.rs`, and `car/look.rs` draws the result.

mod catalogue;
mod paint;

use bevy::prelude::*;

pub use catalogue::PartSpec;
pub(crate) use catalogue::{Lens, Shape, lens};
pub(crate) use paint::from_hex;
pub use paint::{Finish, Paint, Pattern, SWATCHES};

use crate::vehicle::{STAT_COUNT, Stat};

/// A place on the car that takes one part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PartSlot {
    #[default]
    Cabin,
    Nose,
    Sides,
    Tail,
    FrontBumper,
    RearBumper,
    Arches,
    Skirts,
    Armour,
    Wing,
    Rims,
    Tyres,
    /// Seen only by its exhaust.
    Engine,
    /// Feeds the gun.
    Reactor,
    /// Turns the gun.
    TurretDrive,
}

impl PartSlot {
    pub const COUNT: usize = Self::ALL.len();
    pub const ALL: [Self; 15] = [
        Self::Cabin,
        Self::Nose,
        Self::Sides,
        Self::Tail,
        Self::FrontBumper,
        Self::RearBumper,
        Self::Arches,
        Self::Skirts,
        Self::Armour,
        Self::Wing,
        Self::Rims,
        Self::Tyres,
        Self::Engine,
        Self::Reactor,
        Self::TurretDrive,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Stable id for files, strings, saves and the console.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Cabin => "cabin",
            Self::Nose => "nose",
            Self::Sides => "sides",
            Self::Tail => "tail",
            Self::FrontBumper => "front-bumper",
            Self::RearBumper => "rear-bumper",
            Self::Arches => "arches",
            Self::Skirts => "skirts",
            Self::Armour => "armour",
            Self::Wing => "wing",
            Self::Rims => "rims",
            Self::Tyres => "tyres",
            Self::Engine => "engine",
            Self::Reactor => "reactor",
            Self::TurretDrive => "turret-drive",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.key() == key)
    }

    /// Whether its parts can be painted.
    pub const fn painted(self) -> bool {
        !matches!(
            self,
            Self::Tyres | Self::Engine | Self::Reactor | Self::TurretDrive
        )
    }

    /// Whether patterns, which run along the car, show on it.
    pub const fn patterned(self) -> bool {
        self.painted() && !matches!(self, Self::Rims)
    }

    /// Every part made for it, the stock one first.
    pub const fn parts(self) -> &'static [PartSpec] {
        catalogue::parts(self)
    }
}

/// Where the rest of the car goes on this one, in the car's local space
/// (forward is -Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mounts {
    pub gun: Vec3,
    /// Where a utility stands on the hood.
    pub hood: Vec3,
    /// The middle of the tail's face, where a utility hangs behind.
    pub back: Vec3,
    /// Half size of the body, with what is bolted to its flanks.
    pub half: Vec3,
    /// How far ahead the front reaches, where a ram plate goes.
    pub front: f32,
}

/// A car put together from parts, and its paint. Everything else about it
/// follows from this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomCar {
    /// Places in `PartSlot::parts`, by slot.
    fitted: [u8; PartSlot::COUNT],
    paint: [Paint; PartSlot::COUNT],
}

impl Default for CustomCar {
    /// The hatchback as it leaves the works.
    fn default() -> Self {
        let mut paint = [Paint::default(); PartSlot::COUNT];
        paint[PartSlot::Rims.index()] = Paint::RIMS;
        let mut car = Self {
            fitted: [0; PartSlot::COUNT],
            paint,
        };
        car.fit(PartSlot::Armour, "none");
        car
    }
}

/// Whether two keys are the same, where `==` cannot be used.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut index = 0;
    while index < a.len() && index < b.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    a.len() == b.len()
}

impl CustomCar {
    /// A car made up ahead of time, as for a race: these parts on the stock
    /// car, painted all over but for the rims. A part there is none of does not
    /// compile.
    pub const fn designed(parts: &[(PartSlot, &str)], paint: Paint, rims: Paint) -> Self {
        let mut car = Self {
            fitted: [0; PartSlot::COUNT],
            paint: [paint; PartSlot::COUNT],
        };
        car.paint[PartSlot::Rims.index()] = rims;
        let mut index = 0;
        while index < parts.len() {
            let (slot, key) = parts[index];
            let made = slot.parts();
            let mut place = 0;
            while !same(made[place].key, key) {
                place += 1;
            }
            car.fitted[slot.index()] = place as u8;
            index += 1;
        }
        car
    }

    /// Place of the part fitted in `slot` among `slot.parts()`.
    pub fn index(&self, slot: PartSlot) -> usize {
        usize::from(self.fitted[slot.index()])
    }

    pub fn part(&self, slot: PartSlot) -> &'static PartSpec {
        &slot.parts()[self.index(slot)]
    }

    /// Fits the part called `key`. Returns whether there is one.
    pub fn fit(&mut self, slot: PartSlot, key: &str) -> bool {
        let found = slot.parts().iter().position(|part| part.key == key);
        if let Some(index) = found {
            self.fitted[slot.index()] = index as u8;
        }
        found.is_some()
    }

    pub fn paint(&self, slot: PartSlot) -> Paint {
        self.paint[slot.index()]
    }

    pub fn set_paint(&mut self, slot: PartSlot, paint: Paint) {
        self.paint[slot.index()] = paint;
    }

    /// Whether the player may fit it. Everything, until parts are found or
    /// bought.
    pub fn unlocked(_slot: PartSlot, _part: &PartSpec) -> bool {
        true
    }

    fn parts(&self) -> impl Iterator<Item = &'static PartSpec> + '_ {
        PartSlot::ALL.into_iter().map(|slot| self.part(slot))
    }

    /// Every stat's level: the stock car's and what each part does to it.
    pub(crate) fn levels(&self) -> [u8; STAT_COUNT] {
        Stat::ALL.map(|stat| {
            let change: i8 = self.parts().map(|part| part.change(stat)).sum();
            catalogue::BASE[stat.index()]
                .saturating_add_signed(change)
                .clamp(1, crate::vehicle::MAX_LEVEL)
        })
    }

    /// Kilograms on top of the stock car's.
    pub(crate) fn extra_mass(&self) -> f32 {
        self.parts().map(|part| f32::from(part.mass)).sum()
    }

    /// See `VehicleSpec::off_road`.
    pub(crate) fn off_road(&self) -> f32 {
        self.part(PartSlot::Tyres).off_road
    }

    pub(crate) fn mounts(&self) -> Mounts {
        let stock = crate::vehicle::VehicleModel::Hatchback.spec();
        let half = stock.body_half_size;
        let mut mounts = Mounts {
            gun: stock.gun_mount,
            hood: stock.hood_mount,
            back: stock.back_mount,
            half,
            front: half.z,
        };
        let mut rear = half.z;
        for part in self.parts() {
            match part.shape {
                Shape::Cabin { gun, .. } => mounts.gun.y = gun,
                Shape::Nose { hood, .. } => mounts.hood.y = hood,
                Shape::Front(reach) => mounts.front = reach.max(half.z),
                Shape::Rear(reach) => rear = reach.max(half.z),
                Shape::Flanks(reach) => mounts.half.x = mounts.half.x.max(reach),
                Shape::Tail { .. } | Shape::Plain => {}
            }
        }
        mounts.back.z = rear;
        mounts
    }

    /// Where the wing stands: on the cabin's rear edge.
    pub(crate) fn wing_mount(&self) -> Vec3 {
        match self.part(PartSlot::Cabin).shape {
            Shape::Cabin { wing, .. } => wing,
            _ => Vec3::ZERO,
        }
    }

    /// Its head and tail lenses.
    pub(crate) fn lenses(&self) -> (&'static [Lens], &'static [Lens]) {
        let heads = match self.part(PartSlot::Nose).shape {
            Shape::Nose { lamps, .. } => lamps,
            _ => &[],
        };
        let tails = match self.part(PartSlot::Tail).shape {
            Shape::Tail { lamps } => lamps,
            _ => &[],
        };
        (heads, tails)
    }

    /// Its lines in a save.
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        for slot in PartSlot::ALL {
            text.push_str(&format!("part {} {}\n", slot.key(), self.part(slot).key));
        }
        for slot in PartSlot::ALL.into_iter().filter(|slot| slot.painted()) {
            text.push_str(&format!(
                "paint {} {}\n",
                slot.key(),
                self.paint(slot).text()
            ));
        }
        text
    }

    /// Reads the rest of a save's `part` or `paint` line. Parts this version
    /// does not know leave the stock one.
    pub(crate) fn parse<'a>(
        &mut self,
        line: &str,
        words: &mut impl Iterator<Item = &'a str>,
    ) -> Option<()> {
        let slot = PartSlot::from_key(words.next()?)?;
        if line == "part" {
            self.fit(slot, words.next()?);
        } else {
            self.set_paint(slot, Paint::parse(words)?);
        }
        Some(())
    }
}

/// What the player wants the car being driven to be; `car/refit.rs` carries
/// it out, also while the drive is paused.
#[derive(Resource, Debug, Default)]
pub struct RefitRequest(pub Option<CustomCar>);
