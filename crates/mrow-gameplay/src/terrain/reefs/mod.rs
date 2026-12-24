//! The Reefs: rare stretches of sea coast walled by cliffs, with sea stacks
//! and skerries standing off them, a lighthouse on a headland and an earth
//! pier running out from a cove to a harpoon gun. Where they are and the
//! shape of their land are pure functions of the seed; what stands on them
//! is in `gameplay/reefs.rs` and `fixtures`.
//!
//! Each large cell holds at most one coast, placed by the continent layer
//! alone like the Spires (`spires/`). A coast is composed in its own frame,
//! where X runs along the shore and Z out to sea, the shore line near Z = 0.

mod basalt;
mod boulders;
mod crag;
mod ground;
mod layout;
mod road;
mod rocks;
mod surf;

use std::sync::{Arc, OnceLock};

use bevy::prelude::*;

use super::{SplitMix, WATER_LEVEL, once_map::OnceMap, smoothstep, solids::surface::Shape};
use ground::{Cover, Ground};
use layout::Layout;
use rocks::Rocks;
use surf::Surf;

pub(crate) use layout::{Stand, Wreck};
pub(crate) use rocks::Part;
pub(crate) use surf::{Strike, Water, size, wave_at};

/// Side of the cells holding at most one coast, in metres. The grid is half
/// a cell off that of the Spires.
const CELL: f32 = 8192.0;
const OFFSET: f32 = CELL / 2.0;
/// How far from its middle a coast reaches, so that none leaves its cell.
const EXTENT: f32 = 1400.0;
/// Nothing this near the world's start.
const START_CLEAR: f32 = 2000.0;
/// Share of the cells with a fitting coast that get one.
const CHANCE: f32 = 0.55;
/// Spots tried in a cell.
const TRIES: usize = 500;
/// The continent layer under open sea, and on plain dry land.
const SEA: f32 = -0.16;
const LAND: f32 = -0.06;
/// How far along the shore the Reefs are the land, and are gone.
const WIDE: (f32, f32) = (430.0, 560.0);
/// How far inland they reach, and are gone.
const INLAND: (f32, f32) = (210.0, 330.0);
/// How far out to sea, and gone.
const SEAWARD: (f32, f32) = (820.0, 980.0);

/// How much higher than they are the Reefs count as for rivers.
const DIVIDE: f32 = 14.0;

/// The coasts of one world seed.
pub struct ReefsMap {
    seed: u32,
    coasts: OnceMap<IVec2, Option<Arc<Reef>>>,
}

impl ReefsMap {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            coasts: OnceMap::default(),
        }
    }

    pub fn cell_of(at: Vec2) -> IVec2 {
        ((at - OFFSET) / CELL).floor().as_ivec2()
    }

    /// The coast in `cell`, if there is one, given the continent layer and
    /// whether the Spires claim a point.
    pub fn in_cell(
        &self,
        cell: IVec2,
        continents: &dyn Fn(Vec2) -> f32,
        taken: &dyn Fn(Vec2) -> bool,
    ) -> Option<Arc<Reef>> {
        self.coasts.get_or_init(cell, || {
            let mut rng = SplitMix::new(self.seed ^ 0x2EEF_5EA0, cell);
            if rng.unit() > CHANCE {
                return None;
            }
            let low = cell.as_vec2() * CELL + OFFSET + EXTENT;
            let span = CELL - 2.0 * EXTENT;
            (0..TRIES)
                .filter_map(|_| {
                    let center = low + Vec2::new(rng.unit(), rng.unit()) * span;
                    let out = Vec2::from_angle(rng.unit() * std::f32::consts::TAU);
                    let fit = fit(center, out, continents)?;
                    (center.length() > START_CLEAR && !taken(center)).then_some((fit, center, out))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, center, out)| Arc::new(Reef::new(rng.next() as u32, center, out)))
        })
    }
}

/// How well a coast at `center` facing `out` suits the land: the shore near
/// the middle, plain land behind it and open sea before it, straight enough
/// along its length. Higher is better.
fn fit(center: Vec2, out: Vec2, continents: &dyn Fn(Vec2) -> f32) -> Option<f32> {
    let side = out.perp();
    let at = |x: f32, z: f32| continents(center + side * x + out * z);
    let mut score = 0.0;
    for x in [-380.0, -190.0, 0.0, 190.0, 380.0] {
        for z in [-420.0, -300.0] {
            if at(x, z) < LAND {
                return None;
            }
        }
        for z in [500.0, 900.0, 1250.0] {
            if at(x, z) > SEA {
                return None;
            }
        }
        // The shore: where the layer is about that of the coast.
        score -= (at(x, 0.0) + 0.125).abs();
    }
    Some(score)
}

/// One stretch of the Reefs: its frame, and once asked for, its land.
pub struct Reef {
    seed: u32,
    center: Vec2,
    /// The frame's Z in the world.
    out: Vec2,
    body: OnceLock<Body>,
    /// Asked for only where they are shown.
    rocks: OnceLock<Rocks>,
    surf: OnceLock<Surf>,
}

struct Body {
    ground: Ground,
    layout: Layout,
}

impl Reef {
    fn new(seed: u32, center: Vec2, out: Vec2) -> Self {
        Self {
            seed,
            center,
            out,
            body: OnceLock::new(),
            rocks: OnceLock::new(),
            surf: OnceLock::new(),
        }
    }

    fn body(&self) -> &Body {
        self.body.get_or_init(|| {
            let ground = Ground::new(self.seed);
            let layout = Layout::new(self.seed, &ground);
            Body { ground, layout }
        })
    }

    fn rocks(&self) -> &Rocks {
        self.rocks.get_or_init(|| {
            let body = self.body();
            Rocks::new(self.seed, &body.ground, &body.layout)
        })
    }

    fn surf(&self) -> &Surf {
        self.surf.get_or_init(|| {
            let Body { ground, layout } = self.body();
            let rocks = self.rocks();
            let hulls: Vec<_> = (layout.wrecks.iter())
                .map(|(wreck, at, bow)| {
                    let half = *bow * wreck.half();
                    (*at - half, *at + half)
                })
                .collect();
            Surf::new(
                |at| ground.at(at, ground::LAND, layout),
                |at| rocks.stand_at(at, ground),
                &hulls,
            )
        })
    }

    pub fn center(&self) -> Vec2 {
        self.center
    }

    /// World `at` in the frame.
    pub(crate) fn to_local(&self, at: Vec2) -> Vec2 {
        let away = at - self.center;
        Vec2::new(away.dot(self.out.perp()), away.dot(self.out))
    }

    /// A way in the frame, in the world.
    pub(crate) fn turned(&self, way: Vec2) -> Vec2 {
        self.out.perp() * way.x + self.out * way.y
    }

    pub(crate) fn to_world(&self, at: Vec2) -> Vec2 {
        self.center + self.turned(at)
    }

    /// The yaw that turns a model's +X to the frame's way `way`.
    pub(crate) fn yaw_of(&self, way: Vec2) -> f32 {
        let way = self.turned(way);
        (-way.y).atan2(way.x)
    }

    /// How much the Reefs are the land at world `at`, 0 to 1.
    pub fn share(&self, at: Vec2) -> f32 {
        let local = self.to_local(at);
        if local.x.abs() >= WIDE.1 || local.y <= -INLAND.1 || local.y >= SEAWARD.1 {
            return 0.0;
        }
        smoothstep(WIDE.1, WIDE.0, local.x.abs())
            * smoothstep(-INLAND.1, -INLAND.0, local.y)
            * smoothstep(SEAWARD.1, SEAWARD.0, local.y)
    }

    /// Whether world `at` is within `margin` metres of the Reefs, so that
    /// nothing else is built there.
    pub fn claims(&self, at: Vec2, margin: f32) -> bool {
        let local = self.to_local(at);
        local.x.abs() < WIDE.1 + margin
            && local.y > -INLAND.1 - margin
            && local.y < SEAWARD.1 + margin
    }

    /// The land's height at world `at`, given the height `land` it would
    /// have without the Reefs; the land shows only at the inland edge.
    pub(super) fn ground(&self, at: Vec2, land: f32) -> f32 {
        let body = self.body();
        let local = self.to_local(at);
        body.ground.at(local, land, &body.layout)
    }

    /// The height rivers take `land` for at world `at`, where the Reefs have
    /// this `share`: a hill all along the shore, without a cove.
    pub(super) fn divide(&self, at: Vec2, land: f32, share: f32) -> f32 {
        let local = self.to_local(at);
        if self.body().ground.coast(local.x) < local.y {
            return land;
        }
        land.lerp(land.max(ground::BROW) + DIVIDE, share)
    }

    /// What the Reefs lay over the ground at world `at`, `y` high.
    pub(super) fn cover(&self, at: Vec2, y: f32) -> Cover {
        let Body { ground, layout } = self.body();
        ground.cover(self.to_local(at), y, layout)
    }

    /// Whether trees and rocks may stand at world `at`.
    pub(super) fn open_ground(&self, at: Vec2) -> bool {
        self.body().layout.open(self.to_local(at))
    }

    /// Whether a tree at world `at` holds out against the wind: none do on
    /// the rocks and by the brow, and few within the Reefs.
    pub(super) fn sheltered(&self, at: Vec2) -> bool {
        let local = self.to_local(at);
        let inland = self.body().ground.coast(local.x) - local.y;
        let few = smoothstep(40.0, 260.0, inland).max(1.0 - self.share(at));
        let lot = SplitMix::new(self.seed, at.round().as_ivec2()).unit();
        (inland > 25.0 || self.share(at) < 0.5) && lot < 0.05 + 0.95 * few * few
    }

    /// Every rock that is built on its own, with its bounds in the frame.
    pub(crate) fn parts(&self) -> Vec<(Part, Vec2, Vec2)> {
        self.rocks().parts(&self.body().ground)
    }

    /// The surface of a rock, in the world but about `middle` of the frame:
    /// fine enough to stand beside, or coarse. Its `uvs` say how open the
    /// air before it is, and how many seconds after they left the open sea
    /// waves wash it, 0 where none do.
    pub(crate) fn rock(&self, part: Part, middle: Vec2, fine: bool) -> Shape {
        let mut shape = self.rocks().mesh(part, &self.body().ground, fine);
        let surf = self.surf();
        for i in 0..shape.positions.len() {
            let (p, n) = (shape.positions[i], shape.normals[i]);
            // The shader takes the whole part for the look: loose stones
            // have 1, and no turf.
            if !matches!(part, Part::Basalt(_)) {
                let loose = f32::from(u8::from(matches!(part, Part::Heap(_))));
                shape.uvs[i].x = shape.uvs[i].x.clamp(0.02, 0.98) + loose;
            }
            if p.y < WATER_LEVEL + 7.0 {
                let washed = surf.at(p.xz() + n.xz() * 2.6);
                shape.uvs[i].y = washed.map_or(0.0, |swell| swell.late().max(0.01));
            }
            let at = self.turned(p.xz() - middle);
            shape.positions[i] = Vec3::new(at.x, p.y, at.y);
            let way = self.turned(n.xz());
            shape.normals[i] = Vec3::new(way.x, n.y, way.y);
        }
        // The frame is a mirror image of the world.
        for corners in shape.indices.chunks_exact_mut(3) {
            corners.swap(1, 2);
        }
        shape
    }

    /// Upright to the beds of the rock, in the world.
    pub(crate) fn dip(&self) -> Vec3 {
        let dip = crag::dip();
        let way = self.turned(dip.xz());
        Vec3::new(way.x, dip.y, way.y)
    }

    /// The sea over the Reefs in tiles, in the frame.
    pub(crate) fn water(&self) -> Vec<Water> {
        self.surf().water()
    }

    /// Where waves strike rock: in the frame, the hardest first.
    pub(crate) fn strikes(&self) -> &[Strike] {
        &self.surf().strikes
    }

    /// How far the waves lift the sea at world `at` at time `now`.
    pub(crate) fn lift(&self, at: Vec2, now: f32) -> f32 {
        self.surf().lift(self.to_local(at), now)
    }

    /// The part of the sea the Reefs draw themselves: its middle in the
    /// world, and half its size along the frame's axes.
    pub(crate) fn sea(&self) -> (Vec2, Vec2) {
        let (middle, half) = Surf::bounds();
        (self.to_world(middle), half)
    }

    /// The frame's Z in the world: out to sea.
    pub(crate) fn out(&self) -> Vec2 {
        self.out
    }

    /// The blowhole's mouth in the world, and how many seconds after they
    /// left the open sea waves reach it.
    pub(crate) fn blowhole(&self) -> Option<(Vec3, f32)> {
        let hole = self.rocks().blowhole?;
        let late = self.surf().at(hole.at + Vec2::Y * 14.0)?.late();
        Some((self.to_world(hole.at).extend(hole.top).xzy(), late + 1.2))
    }

    /// What stands on the Reefs, in the frame.
    pub(crate) fn stands(&self) -> &[Stand] {
        &self.body().layout.stands
    }

    /// The fences of the Reefs, each from post to post, in the world.
    pub(super) fn fences(&self) -> Vec<Vec<Vec2>> {
        (self.body().layout.fences.iter())
            .map(|fence| fence.iter().map(|at| self.to_world(*at)).collect())
            .collect()
    }

    /// The lighthouse's foot in the world, and its door's way.
    pub fn lighthouse(&self) -> (Vec3, Vec2) {
        let body = self.body();
        let (at, door) = body.layout.lighthouse;
        let y = body.ground.pad();
        (self.to_world(at).extend(y).xzy(), self.turned(door))
    }

    /// The harpoon gun's foot in the world, and the way it looks out.
    pub fn harpoon(&self) -> (Vec3, Vec2) {
        let pier = &self.body().layout.pier;
        let at = pier.end();
        let y = pier.top;
        (self.to_world(at).extend(y).xzy(), self.turned(pier.way))
    }

    /// Where the earth pier leaves the beach in the world, and its way out.
    pub fn pier(&self) -> (Vec2, Vec2) {
        let pier = &self.body().layout.pier;
        (self.to_world(pier.root), self.turned(pier.way))
    }

    /// The wrecks lying off the coast, in the world: where, and the way
    /// their bows point.
    pub(crate) fn wrecks(&self) -> Vec<(Wreck, Vec2, Vec2)> {
        (self.body().layout.wrecks.iter())
            .map(|(wreck, at, bow)| (*wreck, self.to_world(*at), self.turned(*bow)))
            .collect()
    }
}

/// The height roads and railways take the Reefs for: under water, so that
/// they keep off the cliffs and the lighthouse's headland.
pub(super) const CLOSED: f32 = WATER_LEVEL - 5.0;
