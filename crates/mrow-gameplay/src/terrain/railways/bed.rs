//! The ground of a railway: the level bed under its track, cut into the land
//! or banked up over it, and the yard of a station.

use bevy::prelude::*;

use super::{RailCell, Stop};
use crate::terrain::{roads::RoadSample, smoothstep};

/// How far a station's yard takes to come back to the land.
const YARD_BLEND: f32 = 26.0;

/// What a railway makes of the ground at one point.
#[derive(Clone, Copy, Debug)]
pub(in crate::terrain) struct Bed {
    /// The nearest track in the open, as a road.
    pub track: Option<RoadSample>,
    /// The station whose yard reaches here.
    pub stop: Option<Stop>,
}

impl RailCell {
    pub(in crate::terrain) fn bed(&self, point: Vec2) -> Option<Bed> {
        let track = RoadSample::among(&self.segments, point);
        let stop = (self.stops.iter().copied()).find(|stop| stop.covers(point, YARD_BLEND));
        (track.is_some() || stop.is_some()).then_some(Bed { track, stop })
    }
}

impl Bed {
    /// `ground` with the yard and the bed laid in, as `RoadSample::shape`.
    pub fn shape(&self, point: Vec2, ground: f32, rock: f32, water: f32) -> f32 {
        let mut height = ground;
        if let Some(stop) = &self.stop {
            let out = smoothstep(0.0, YARD_BLEND, stop.outside(point));
            height = stop.middle.y + (height - stop.middle.y) * out;
        }
        match &self.track {
            Some(track) => track.shape(height, rock, water),
            None => height,
        }
    }

    /// How much of the ground here is trodden stone and earth, 0 to 1.
    pub fn stony(&self, point: Vec2) -> f32 {
        let beside = self.track.map_or(0.0, |track| track.shoulder());
        beside.max(self.paved(point))
    }

    /// How much of it is a station's yard, 0 to 1.
    pub fn paved(&self, point: Vec2) -> f32 {
        (self.stop).map_or(0.0, |stop| smoothstep(0.6, -0.6, stop.outside(point)))
    }

    /// Whether props must keep off.
    pub fn clear(&self, point: Vec2) -> bool {
        self.track.is_some_and(|track| track.clear())
            || (self.stop).is_some_and(|stop| stop.covers(point, 4.0))
    }
}

impl Stop {
    /// How far `at` is outside the station's yard, negative inside.
    fn outside(&self, at: Vec2) -> f32 {
        let (along, across) = self.local(at);
        let (low, high) = Self::YARD;
        let beyond = Vec2::new(
            along.abs() - Self::HALF_LENGTH,
            (low - across).max(across - high),
        );
        beyond.max(Vec2::ZERO).length() + beyond.max_element().min(0.0)
    }

    /// Whether `at` is on the station, `margin` metres included.
    pub fn covers(&self, at: Vec2, margin: f32) -> bool {
        self.outside(at) < margin
    }

    /// Metres along the track from the station's middle, and across it
    /// toward the town.
    pub fn local(&self, at: Vec2) -> (f32, f32) {
        let off = at - self.middle.xz();
        (off.dot(self.along), off.dot(self.town))
    }

    /// The square all of its ground lies in.
    pub(super) fn bounds(&self) -> (Vec2, Vec2) {
        let reach = Self::HALF_LENGTH + YARD_BLEND + 1.0;
        (self.middle.xz() - reach, self.middle.xz() + reach)
    }
}
