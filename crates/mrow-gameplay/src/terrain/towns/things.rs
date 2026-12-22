//! What stands about a town, one fixture at a time (`fixtures.rs`), and the
//! checks that keep it clear of streets, walls and other things.

use bevy::prelude::*;

use super::Town;
use crate::terrain::fixtures::Fixture;

/// A fixture standing in a town.
#[derive(Clone, Copy, Debug)]
pub(in crate::terrain) struct Thing {
    pub fixture: Fixture,
    /// Relative to the town's centre.
    pub at: Vec2,
    /// The way its local X points.
    pub along: Vec2,
    pub variant: u32,
}

impl Thing {
    pub fn new(fixture: Fixture, at: Vec2, along: Vec2, variant: u32) -> Self {
        Self {
            fixture,
            at,
            along,
            variant,
        }
    }

    /// One turned so its front looks along `toward`.
    pub fn facing(fixture: Fixture, at: Vec2, toward: Vec2, variant: u32) -> Self {
        Self::new(fixture, at, -toward.perp(), variant)
    }
}

/// `fixture` laid end to end from `from` to `to` in lengths of `each`, drawn
/// up a little so no gap is left.
pub(super) fn run(fixture: Fixture, from: Vec2, to: Vec2, each: f32, variant: u32) -> Vec<Thing> {
    let length = from.distance(to);
    if length < each * 0.5 {
        return Vec::new();
    }
    let along = (to - from) / length;
    let count = (length / each).ceil().max(1.0) as usize;
    let step = length / count as f32;
    (0..count)
        .map(|i| {
            let at = from + along * (step * (i as f32 + 0.5));
            Thing::new(fixture, at, along, variant)
        })
        .collect()
}

/// Puts things about a town where there is room.
pub(super) struct Placer<'a> {
    pub town: &'a Town,
    pub things: Vec<Thing>,
    /// Round spots kept free, or taken.
    taken: Vec<(Vec2, f32)>,
}

impl<'a> Placer<'a> {
    pub fn new(town: &'a Town) -> Self {
        Self {
            town,
            things: Vec::new(),
            taken: Vec::new(),
        }
    }

    /// Keeps a spot free of whatever is placed later.
    pub fn keep_free(&mut self, at: Vec2, radius: f32) {
        self.taken.push((at, radius));
    }

    pub fn room(&self, at: Vec2, radius: f32) -> bool {
        (self.taken.iter()).all(|(other, theirs)| other.distance(at) > radius + theirs)
    }

    /// Whether nothing of `fixture` stands within `distance`.
    pub fn apart(&self, fixture: Fixture, at: Vec2, distance: f32) -> bool {
        (self.things.iter())
            .all(|thing| thing.fixture != fixture || thing.at.distance(at) > distance)
    }

    /// Whether a spot is on a pavement: off every street by `kerb`, and
    /// `wall` from any building.
    pub fn on_pavement(&self, at: Vec2, kerb: f32, wall: f32) -> bool {
        self.town.off_street(at) >= kerb && !self.town.built_within(at, wall)
    }

    /// Stands `thing`, which takes up `radius`.
    pub fn stand(&mut self, thing: Thing, radius: f32) {
        self.taken.push((thing.at, radius));
        self.things.push(thing);
    }
}
