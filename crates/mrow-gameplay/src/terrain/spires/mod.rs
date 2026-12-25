//! The Spires: rare drowned forests of rock, each standing in a strait
//! between two shores and crossed by one long sea road. This is where they
//! are and what they are made of, as pure functions of the seed; building
//! and showing the rock is up to `gameplay/spires.rs`.
//!
//! Each large cell holds at most one crossing, placed by the continent layer
//! alone, so everything else about the land may depend on it. A crossing is
//! composed in its own frame, where the road runs down Z.

mod course;
mod falls;
mod ground;
mod layout;
mod pier;
mod plants;
mod rock;
mod viaduct;
mod wayside;

use std::sync::{Arc, OnceLock};

use bevy::prelude::*;

use super::{
    PropPlacement, SplitMix, WATER_LEVEL,
    once_map::OnceMap,
    smoothstep,
    solids::{noise, surface},
};
use course::{Course, REACH, STEP};
use ground::{APRON, Ground};
use layout::Layout;
use pier::Pier;
use rock::{Grain, Rock, Standing};

pub(crate) use falls::Fall;
pub(crate) use surface::Shape;
pub(crate) use viaduct::Viaduct;
pub(super) use wayside::placed;

/// Side of the cell holding at most one crossing, in metres.
const CELL: f32 = 8192.0;
/// How far from its middle a crossing reaches, so that none leaves its cell.
const EXTENT: f32 = 1300.0;
/// Nothing this near the world's start.
const START_CLEAR: f32 = 2600.0;
/// Share of the cells with a strait that suits one that get one.
const CHANCE: f32 = 0.45;
/// Spots tried in a cell.
const TRIES: usize = 400;
/// The continent layer under open sea, and on plain dry land.
const SEA: f32 = -0.15;
const LAND: f32 = -0.055;
/// Least share of the strait that must be open sea already.
const WET: f32 = 0.6;
/// How far to each side of the road the Spires are the land, and are gone.
const WIDE: (f32, f32) = (480.0, 610.0);
/// The same along it.
const LONG: (f32, f32) = (900.0, 1000.0);
/// Side of the squares rocks are listed by.
const SQUARE: f32 = 64.0;
/// Squares across the frame.
const SQUARES: i32 = 44;

/// The crossings of one world seed.
pub struct SpiresMap {
    seed: u32,
    crossings: OnceMap<IVec2, Option<Arc<Crossing>>>,
}

impl SpiresMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            crossings: OnceMap::default(),
        }
    }

    pub fn cell_of(at: Vec2) -> IVec2 {
        (at / CELL).floor().as_ivec2()
    }

    /// The crossing in `cell`, if there is one, given the continent layer.
    pub fn in_cell(&self, cell: IVec2, continents: &dyn Fn(Vec2) -> f32) -> Option<Arc<Crossing>> {
        self.crossings.get_or_init(cell, || {
            let mut rng = SplitMix::new(self.seed ^ 0x5B1E_5000, cell);
            if rng.unit() > CHANCE {
                return None;
            }
            let low = cell.as_vec2() * CELL + EXTENT;
            let span = CELL - 2.0 * EXTENT;
            (0..TRIES)
                .filter_map(|_| {
                    let center = low + Vec2::new(rng.unit(), rng.unit()) * span;
                    let ahead = Vec2::from_angle(rng.unit() * std::f32::consts::PI);
                    let fit = fit(center, ahead, continents)?;
                    (center.length() > START_CLEAR).then_some((fit, center, ahead))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, center, ahead)| Arc::new(Crossing::new(rng.next() as u32, center, ahead)))
        })
    }
}

/// How well a crossing at `center` along `ahead` suits the land: between two
/// shores with country behind them, over as much sea as can be.
fn fit(center: Vec2, ahead: Vec2, continents: &dyn Fn(Vec2) -> f32) -> Option<f32> {
    let at = |x: f32, z: f32| continents(center + ahead * z - ahead.perp() * x);
    for end in [-1.0, 1.0] {
        for (x, z) in [
            (0.0, 1000.0),
            (0.0, 1250.0),
            (0.0, 1600.0),
            (-90.0, 960.0),
            (90.0, 960.0),
        ] {
            if at(x, z * end) < LAND {
                return None;
            }
        }
    }
    let mut wet = 0;
    for x in -2..=2 {
        for z in -3..=3 {
            wet += u32::from(at(x as f32 * 220.0, z as f32 * 220.0) < SEA);
        }
    }
    let wet = wet as f32 / 35.0;
    (wet >= WET).then_some(wet)
}

/// One of the Spires: its frame, its road, and once asked for, its rock.
pub struct Crossing {
    seed: u32,
    center: Vec2,
    /// The frame's Z in the world.
    ahead: Vec2,
    course: Course,
    body: OnceLock<Body>,
}

/// The rock and all that follows from it.
struct Body {
    layout: Layout,
    grain: Grain,
    ground: Ground,
    pier: Option<Pier>,
    /// The rocks whose fallen stone reaches each square.
    near: Vec<Vec<u16>>,
    wayside: OnceLock<Vec<wayside::Stand>>,
}

/// A part of the Spires that is built and shown on its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    pub part: Part,
    /// The box around it seen from above, in the crossing's frame.
    pub low: Vec2,
    pub high: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Rock(usize),
    Viaduct(usize, usize),
}

/// A point of a sea road, in the world.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoadSpot {
    pub at: Vec2,
    pub y: f32,
    pub bridge: bool,
}

impl Crossing {
    fn new(seed: u32, center: Vec2, ahead: Vec2) -> Self {
        Self {
            seed,
            center,
            ahead,
            course: Course::new(seed),
            body: OnceLock::new(),
        }
    }

    fn body(&self) -> &Body {
        self.body.get_or_init(|| {
            let ground = Ground::new(self.seed);
            let pier = Pier::new(&self.course, &ground);
            let layout = Layout::new(self.seed, &self.course, pier.as_ref());
            let mut near = vec![Vec::new(); (SQUARES * SQUARES) as usize];
            for (i, rock) in layout.rocks.iter().enumerate() {
                for (square, list) in near.iter_mut().enumerate() {
                    let square = IVec2::new(square as i32 % SQUARES, square as i32 / SQUARES);
                    let middle = ((square - SQUARES / 2).as_vec2() + 0.5) * SQUARE;
                    if rock.holds(middle, SQUARE / 2.0 + APRON) {
                        list.push(i as u16);
                    }
                }
            }
            Body {
                layout,
                grain: Grain::new(self.seed),
                ground,
                pier,
                near,
                wayside: OnceLock::new(),
            }
        })
    }

    pub fn center(&self) -> Vec2 {
        self.center
    }

    /// The way the road runs, over all.
    pub fn ahead(&self) -> Vec2 {
        self.ahead
    }

    /// Where something built about `at` in the frame stands in the world.
    pub(crate) fn transform_at(&self, at: Vec2) -> Transform {
        Transform::from_translation(self.to_world(at).extend(0.0).xzy())
            .with_rotation(Quat::from_rotation_y(self.ahead.x.atan2(self.ahead.y)))
    }

    /// World `at` in the frame.
    pub(crate) fn to_local(&self, at: Vec2) -> Vec2 {
        let away = at - self.center;
        Vec2::new(away.perp_dot(self.ahead), away.dot(self.ahead))
    }

    /// How high the rock over world `at` reaches, about, if there is any.
    pub(crate) fn rock_top(&self, at: Vec2) -> Option<f32> {
        let at = self.to_local(at);
        (self.body().layout.rocks.iter())
            .filter(|rock| rock.holds(at, 0.0))
            .filter_map(|rock| rock.top(at))
            .max_by(f32::total_cmp)
    }

    fn turned(&self, way: Vec2) -> Vec2 {
        self.ahead * way.y - self.ahead.perp() * way.x
    }

    fn to_world(&self, at: Vec2) -> Vec2 {
        self.center + self.turned(at)
    }

    /// How much the Spires are the land at world `at`, 0 to 1.
    pub fn share(&self, at: Vec2) -> f32 {
        let local = self.to_local(at);
        if local.y.abs() >= LONG.1 {
            return 0.0;
        }
        let off = (local.x - self.course.x_at(local.y)).abs();
        smoothstep(WIDE.1, WIDE.0, off) * smoothstep(LONG.1, LONG.0, local.y.abs())
    }

    /// What the sea road is like where it passes nearest to world `at`, if
    /// that is within `reach` metres.
    pub(crate) fn road_near(&self, at: Vec2, reach: f32) -> Option<course::Near> {
        self.course.near(self.to_local(at), reach)
    }

    /// Whether world `at` is within `margin` metres of the Spires, so that
    /// nothing else is built there.
    pub fn claims(&self, at: Vec2, margin: f32) -> bool {
        let local = self.to_local(at);
        local.y.abs() < LONG.1 + margin
            && (local.x - self.course.x_at(local.y)).abs() < WIDE.1 + margin
    }

    /// The land's height at world `at`.
    pub(super) fn ground(&self, at: Vec2) -> f32 {
        self.ground_at(self.to_local(at))
    }

    fn ground_at(&self, at: Vec2) -> f32 {
        let body = self.body();
        let square = (at / SQUARE).floor().as_ivec2() + SQUARES / 2;
        let inside = square.cmpge(IVec2::ZERO).all() && square.cmplt(IVec2::splat(SQUARES)).all();
        let near: &[u16] = if inside {
            &body.near[(square.y * SQUARES + square.x) as usize]
        } else {
            &[]
        };
        let rocks = near.iter().map(|&i| &body.layout.rocks[i as usize]);
        body.ground.at(at, &self.course, body.pier.as_ref(), rocks)
    }

    /// Whether rock stands within about `margin` of a place in the frame, up
    /// to a man's height over its ground.
    fn in_rock(&self, at: Vec2, margin: f32) -> bool {
        let body = self.body();
        let y = self.ground_at(at);
        let over = Rock::over(&self.course, &body.grain, at);
        (body.layout.rocks.iter())
            .filter(|rock| rock.holds(at, margin))
            .any(|rock| {
                [0.5, 2.0]
                    .iter()
                    .any(|h| rock.solid(at.extend(y + h).xzy(), over, &body.grain) < margin)
            })
    }

    /// Whether anything may grow at world `at` on ground at height `y`.
    pub(super) fn open_ground(&self, at: Vec2, y: f32) -> bool {
        let body = self.body();
        let at = self.to_local(at);
        if body.pier.as_ref().is_some_and(|pier| pier.takes(at, 1.6)) {
            return false;
        }
        !(body.layout.rocks.iter()).any(|rock| {
            rock.holds(at, 0.0) && rock.solid(at.extend(y + 1.0).xzy(), None, &body.grain) < 0.8
        })
    }

    fn wayside(&self) -> &[wayside::Stand] {
        (self.body().wayside).get_or_init(|| wayside::along(self))
    }

    /// The sea road from shore to shore, a point every 4 m.
    pub(crate) fn road(&self) -> Vec<RoadSpot> {
        (self.course.points.iter())
            .step_by((4.0 / STEP) as usize)
            .map(|point| RoadSpot {
                at: self.to_world(point.at),
                y: point.y,
                bridge: point.bridge > 0.5,
            })
            .collect()
    }

    /// Everything that is built, in the crossing's frame.
    pub(crate) fn pieces(&self) -> Vec<Piece> {
        let layout = &self.body().layout;
        let rocks = layout.rocks.iter().enumerate().map(|(i, rock)| Piece {
            part: Part::Rock(i),
            low: rock.min.xz(),
            high: rock.max.xz(),
        });
        let viaducts = self.course.viaducts().into_iter().map(|(first, last)| {
            let points = &self.course.points[first..=last];
            let low = points.iter().map(|p| p.at).reduce(Vec2::min);
            let high = points.iter().map(|p| p.at).reduce(Vec2::max);
            Piece {
                part: Part::Viaduct(first, last),
                low: low.unwrap_or_default() - 6.0,
                high: high.unwrap_or_default() + 6.0,
            }
        });
        rocks.chain(viaducts).collect()
    }

    /// The surface of a rock: fine enough to stand beside, or `coarse`.
    pub(crate) fn rock(&self, index: usize, coarse: bool) -> Shape {
        let body = self.body();
        let rock = &body.layout.rocks[index];
        let cell = if coarse { COARSE } else { rock.cell };
        let standing = Standing {
            rock,
            course: &self.course,
            grain: &body.grain,
        };
        surface::mesh(&standing, cell)
    }

    /// What grows on the rock whose coarse surface is `shape`.
    pub(crate) fn plants(&self, index: usize, shape: &Shape) -> Vec<PropPlacement> {
        let body = self.body();
        let rock = &body.layout.rocks[index];
        plants::on_rock(self.seed, rock, shape, &self.course, &body.grain)
    }

    pub(crate) fn viaduct(&self, first: usize, last: usize) -> Viaduct {
        viaduct::build(&self.course, first, last)
    }

    /// The waterfalls that come down a rock.
    pub(crate) fn falls(&self, rock: usize) -> Vec<Fall> {
        let body = self.body();
        (body.layout.springs.iter())
            .filter(|spring| spring.rock == rock)
            .filter_map(|spring| self.fall(spring))
            .collect()
    }

    fn fall(&self, spring: &layout::Spring) -> Option<Fall> {
        let body = self.body();
        let rock = &body.layout.rocks[spring.rock];
        falls::build(rock, spring, &self.course, &body.grain)
    }

    /// How worn the ground is at world `at` by the way to the pier.
    pub(super) fn trodden(&self, at: Vec2) -> f32 {
        let pier = self.body().pier.as_ref();
        pier.map_or(0.0, |pier| pier.trodden(self.to_local(at)))
    }

    /// Where the pier leaves the shore in the world, and the way it runs.
    pub fn pier(&self) -> Option<(Vec2, Vec2)> {
        let pier = self.body().pier.as_ref()?;
        Some((self.to_world(pier.root), self.turned(pier.way)))
    }

    /// The height of the viaduct or pier at `at`, if one is there.
    pub fn deck(&self, at: Vec2) -> Option<f32> {
        (self.road().into_iter())
            .filter(|spot| spot.bridge && spot.at.distance(at) < 4.0)
            .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
            .map(|spot| spot.y)
            .or_else(|| self.body().pier.as_ref()?.deck(self.to_local(at)))
    }

    /// World points along its middle, for finding it: the shores.
    pub fn shores(&self) -> [Vec2; 2] {
        let points = &self.course.points;
        [points[0].at, points[points.len() - 1].at].map(|at| self.to_world(at))
    }
}

/// Edge of the cells of a rock's coarse mesh, in metres.
const COARSE: f32 = 3.4;

/// How far a crossing's road reaches from its middle.
pub(super) const ROAD_REACH: f32 = REACH + 300.0;

/// The height roads and railways take the Spires' land for: under water, as
/// the sea road is the only way over.
pub(super) const CLOSED: f32 = WATER_LEVEL - 5.0;
