//! What the places of interest remember of the player, and until when: which
//! pumps are dry, which guards are dead and which towns raiders sacked last
//! until the day after; the towns the player saved from them stay so. All are
//! saved with the game.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Visits {
    /// The day a gas station or a garage last mended the car, by its region
    /// and its number there.
    pub(crate) mended: BTreeMap<(i32, i32, u8), u32>,
    /// The day a gas station's pumps blew up, by its region.
    pub(crate) blown: BTreeMap<(i32, i32), u32>,
    /// The day a place lost the last of its raiders (`enemies/guards.rs`),
    /// by its middle in whole metres.
    pub(crate) cleared: BTreeMap<(i32, i32), u32>,
    /// The night the wrecks off a coast of the Reefs were sent back down
    /// (`ships/wake.rs`), by its cell.
    pub(crate) laid: BTreeMap<(i32, i32), u32>,
    /// The coasts whose wrecks found home (`ships/wake/home.rs`), for good.
    pub(crate) rested: BTreeSet<(i32, i32)>,
    /// The day a railway station's clock was broken (`places/clock.rs`), by
    /// the middle of its track in whole metres.
    pub(crate) stopped: BTreeMap<(i32, i32), u32>,
    /// The day a town fell to raiders (`enemies/siege.rs`), by its region.
    pub(crate) sacked: BTreeMap<(i32, i32), u32>,
    /// The towns saved from them, for good.
    pub(crate) rescued: BTreeSet<(i32, i32)>,
}

impl Visits {
    pub(crate) fn mend(&mut self, region: IVec2, shop: u8, today: u32) {
        self.mended.retain(|_, day| *day >= today);
        self.mended.insert((region.x, region.y, shop), today);
    }

    pub(crate) fn blow_up(&mut self, region: IVec2, today: u32) {
        self.blown.retain(|_, day| *day >= today);
        self.blown.insert((region.x, region.y), today);
        self.mend(region, 0, today);
    }

    pub(crate) fn blown(&self, region: IVec2, today: u32) -> bool {
        self.blown.get(&(region.x, region.y)) == Some(&today)
    }

    pub(crate) fn clear(&mut self, place: IVec2, today: u32) {
        self.cleared.retain(|_, day| *day >= today);
        self.cleared.insert((place.x, place.y), today);
    }

    pub(crate) fn cleared(&self, place: IVec2, today: u32) -> bool {
        self.cleared.get(&(place.x, place.y)) == Some(&today)
    }

    pub(crate) fn lay(&mut self, coast: IVec2, tonight: u32) {
        self.laid.retain(|_, night| *night >= tonight);
        self.laid.insert((coast.x, coast.y), tonight);
    }

    pub(crate) fn laid(&self, coast: IVec2, tonight: u32) -> bool {
        self.laid.get(&(coast.x, coast.y)) == Some(&tonight)
    }

    pub(crate) fn rest(&mut self, coast: IVec2) {
        self.rested.insert((coast.x, coast.y));
    }

    pub(crate) fn rested(&self, coast: IVec2) -> bool {
        self.rested.contains(&(coast.x, coast.y))
    }

    pub(crate) fn at_rest(&self) -> impl Iterator<Item = IVec2> + '_ {
        self.rested.iter().map(|(x, z)| IVec2::new(*x, *z))
    }

    pub(crate) fn stop(&mut self, station: IVec2, today: u32) {
        self.stopped.retain(|_, day| *day >= today);
        self.stopped.insert((station.x, station.y), today);
    }

    pub(crate) fn stopped(&self, station: IVec2, today: u32) -> bool {
        self.stopped.get(&(station.x, station.y)) == Some(&today)
    }

    pub(crate) fn sack(&mut self, town: IVec2, today: u32) {
        self.sacked.retain(|_, day| *day >= today);
        self.sacked.insert((town.x, town.y), today);
    }

    pub(crate) fn sacked(&self, town: IVec2, today: u32) -> bool {
        self.sacked.get(&(town.x, town.y)) == Some(&today)
    }

    pub(crate) fn rescue(&mut self, town: IVec2) {
        self.rescued.insert((town.x, town.y));
    }

    pub(crate) fn rescued(&self, town: IVec2) -> bool {
        self.rescued.contains(&(town.x, town.y))
    }

    /// Whether a station has nothing left to give today.
    pub(crate) fn dry(&self, region: IVec2, shop: u8, today: u32) -> bool {
        self.mended.get(&(region.x, region.y, shop)) == Some(&today)
    }
}
