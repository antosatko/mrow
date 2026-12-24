//! A way along the lines that meet at a station, measured from there: past
//! it toward the next town is ahead, back toward the last one is behind. A
//! station at the end of its railway has a line to one side only.

use std::sync::Arc;

use bevy::prelude::*;

use super::trains::pose;
use crate::terrain::{Line, RailStop, Terrain};

#[derive(Clone)]
pub(super) struct Route {
    /// The line that ends at the station, and the one that starts there.
    into: Option<Arc<Line>>,
    on: Option<Arc<Line>>,
}

impl Route {
    pub(super) fn through(stop: &RailStop, terrain: &Terrain) -> Option<Self> {
        let at = stop.middle.xz();
        let lines = terrain.height.railways.lines_near(at, at, &terrain.height);
        let with = |end: usize| lines.iter().find(|line| line.stops[end] == *stop).cloned();
        let route = Self {
            into: with(1),
            on: with(0),
        };
        (route.into.is_some() || route.on.is_some()).then_some(route)
    }

    /// How far it goes behind the station and ahead of it.
    pub(super) fn ends(&self) -> [f32; 2] {
        let long = |line: &Option<Arc<Line>>| line.as_ref().map_or(0.0, |line| line.length());
        [-long(&self.into), long(&self.on)]
    }

    /// Whether it goes on to both sides.
    pub(super) fn goes_on(&self) -> bool {
        self.into.is_some() && self.on.is_some()
    }

    /// The line `x` metres past the station, and how far along that is. Past
    /// an end it is the line that ends there.
    fn on(&self, x: f32) -> Option<(&Arc<Line>, f32)> {
        let into = (self.into.as_ref()).map(|line| (line, line.length() + x));
        let on = self.on.as_ref().map(|line| (line, x));
        if x < 0.0 { into.or(on) } else { on.or(into) }
    }

    /// The middle of the bed there.
    pub(super) fn at(&self, x: f32) -> Vec3 {
        self.on(x)
            .map_or(Vec3::ZERO, |(line, along)| line.at(along))
    }

    /// Where a carriage with its middle there stands on the track of `side`,
    /// looking ahead.
    pub(super) fn pose(&self, side: f32, x: f32) -> (Vec3, Quat) {
        self.on(x)
            .map_or_else(default, |(line, along)| pose(line, side, along))
    }

    /// How far past the station a place on `line` is, if it is one of these.
    pub(super) fn place(&self, line: &Arc<Line>, along: f32) -> Option<f32> {
        let same = |own: &Option<Arc<Line>>| own.as_ref().is_some_and(|own| Arc::ptr_eq(own, line));
        if same(&self.into) {
            Some(along - line.length())
        } else {
            same(&self.on).then_some(along)
        }
    }
}
