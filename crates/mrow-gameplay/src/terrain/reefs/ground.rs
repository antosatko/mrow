//! The land of the Reefs in their frame: a plateau behind a ragged cliff
//! with a headland, clefts and caves, a cove whose beach ramps down to the
//! water, and the sea floor falling away. The height field only makes the
//! ground behind the cliff's face: the face itself is rock of its own
//! (`cliff.rs`), standing before it. `layout.rs` adds the earth pier.

use bevy::prelude::*;
use noise::{NoiseFn, Perlin};

use super::{WATER_LEVEL, layout::Layout, smoothstep};

/// The land by the shore, for what does not ask for the true height: it
/// shows only farther inland.
pub(super) const LAND: f32 = WATER_LEVEL + 15.0;
/// The plateau's height over the water by the brow, and how much it varies.
const RIM: f32 = 15.0;
const ROLLING: f32 = 3.4;
/// Least and most the plateau is as it follows the land behind it.
const TOP: (f32, f32) = (13.0, 17.5);
/// The highest the plateau is.
pub(super) const BROW: f32 = WATER_LEVEL + 19.0;
/// How far inland the brow has its own height, and where the land's takes
/// over.
const OWN: (f32, f32) = (18.0, 70.0);
/// How far the ground's own step reaches, behind the face of rock.
const FACE: f32 = 2.6;
/// How far behind the shore line the ground's step begins, so that the rock
/// stands before it.
const BEHIND: f32 = 2.6;
/// Rock faces the shore this far to each side of the middle, and is gone.
pub(super) const FACED: (f32, f32) = (415.0, 435.0);
/// Grades of the cove's beach: up from the water, and down under it.
const BEACH_UP: f32 = 0.16;
const BEACH_DOWN: f32 = 0.075;
/// How deep the sea is at the cliff's foot, and out in the open.
const FOOT: f32 = 2.5;
const DEEP: f32 = 15.0;
/// How far out the sea reaches its full depth.
const SHELF: f32 = 220.0;
/// How far back from the cliff's brow the lighthouse stands.
const LIGHT_BACK: f32 = 27.0;
/// Level ground round the lighthouse: flat within the first, gone at the
/// second.
pub(super) const PAD: (f32, f32) = (22.0, 32.0);

/// A cave the sea has cut into the cliff.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cave {
    /// Where along the shore.
    pub x: f32,
    pub half: f32,
    pub high: f32,
    pub deep: f32,
}

/// A narrow inlet: where along the shore, how wide and how far in.
#[derive(Clone, Copy, Debug)]
struct Cleft {
    x: f32,
    wide: f32,
    deep: f32,
}

/// How much of the ground each kind covers, 0 to 1, laid one over another in
/// this order.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::terrain) struct Cover {
    pub sand: f32,
    /// Stones and bare rock.
    pub rock: f32,
    /// What the last tide wetted, and the weed it left.
    pub wet: f32,
    pub grass: f32,
    /// Trodden earth, and the gravel in it.
    pub earth: f32,
    pub gravel: f32,
    /// Grass between the wheels on the road, and the earth they churned.
    pub tufts: f32,
    pub churned: f32,
}

pub(super) struct Ground {
    noise: Perlin,
    /// Where along the shore the headland juts out, and how far.
    pub head: f32,
    head_out: f32,
    /// Where along the shore the cove is, and how far it bites in.
    pub cove: f32,
    cove_in: f32,
    /// Where the lighthouse stands.
    pub light: Vec2,
    pub caves: Vec<Cave>,
    clefts: Vec<Cleft>,
}

impl Ground {
    pub fn new(seed: u32) -> Self {
        let mut rng = super::SplitMix::new(seed, IVec2::new(7, 11));
        let head = (rng.unit() - 0.5) * 220.0;
        // The cove lies to the side of the headland with more room, close by
        // but clear of the lighthouse's level ground.
        let side = if head > 0.0 { -1.0 } else { 1.0 };
        let cove = head + side * (90.0 + rng.unit() * 20.0);
        let mut ground = Self {
            noise: Perlin::new(seed),
            head,
            head_out: 45.0 + rng.unit() * 20.0,
            cove,
            cove_in: 30.0 + rng.unit() * 12.0,
            light: Vec2::ZERO,
            caves: Vec::new(),
            clefts: Vec::new(),
        };
        // Clefts and caves, clear of the cove, the headland's works and
        // each other. The first cave is the one seen from the pier.
        let mut taken = vec![(cove, 74.0), (head, 34.0)];
        let mut spot = |low: f32, high: f32, room: f32, rng: &mut super::SplitMix| {
            for _ in 0..60 {
                let x = low + (high - low) * rng.unit();
                if x.abs() < 385.0 && taken.iter().all(|(at, wide)| (x - at).abs() > wide + room) {
                    taken.push((x, room));
                    return Some(x);
                }
            }
            None
        };
        let far = cove + side * 130.0;
        for (low, high) in [
            (cove + side * 76.0, far),
            (-380.0, 380.0),
            (-380.0, 380.0),
            (-380.0, 380.0),
        ] {
            if let Some(x) = spot(low.min(high), low.max(high), 16.0, &mut rng) {
                ground.caves.push(Cave {
                    x,
                    half: 3.6 + rng.unit() * 2.4,
                    high: 6.0 + rng.unit() * 3.0,
                    deep: 10.0 + rng.unit() * 3.0,
                });
            }
        }
        for _ in 0..5 {
            if let Some(x) = spot(-385.0, 385.0, 14.0, &mut rng) {
                ground.clefts.push(Cleft {
                    x,
                    wide: 4.5 + rng.unit() * 4.0,
                    deep: 11.0 + rng.unit() * 11.0,
                });
            }
        }
        ground.light = Vec2::new(head, ground.coast(head) - LIGHT_BACK);
        ground
    }

    /// Noise at `p` metres over `scale`, about -1 to 1, from one of a few
    /// layers.
    pub fn n(&self, p: Vec2, scale: f32, layer: f32) -> f32 {
        let q = p / scale;
        self.noise.get([
            f64::from(q.x) + f64::from(layer) * 31.7,
            f64::from(q.y) - f64::from(layer) * 17.3,
        ]) as f32
    }

    /// How far out the shore line is at `x`.
    pub fn coast(&self, x: f32) -> f32 {
        let bump = |middle: f32, wide: f32| (-((x - middle) / wide).powi(2)).exp();
        let p = Vec2::new(x, 0.0);
        let clefts: f32 = (self.clefts.iter())
            .filter(|cleft| (x - cleft.x).abs() < cleft.wide * 3.0)
            .map(|cleft| cleft.deep * bump(cleft.x, cleft.wide))
            .sum();
        9.0 * self.n(p, 60.0, 1.0)
            + 4.0 * self.n(p, 17.0, 2.0)
            + self.head_out * bump(self.head, 46.0)
            - self.cove_in * bump(self.cove, 38.0)
            - clefts
    }

    /// How much of the shore at `x` is the cove's beach, 0 to 1.
    pub fn in_cove(&self, x: f32) -> f32 {
        smoothstep(0.3, 0.8, (-((x - self.cove) / 42.0).powi(2)).exp())
    }

    /// How far behind the shore line at `x` the ground's own step begins:
    /// farther over the caves, whose roofs are of rock.
    pub fn behind(&self, x: f32) -> f32 {
        let caves = (self.caves.iter())
            .map(|cave| {
                let off = ((x - cave.x) / (cave.half + 2.5)).abs();
                (cave.deep + 1.5) * smoothstep(1.7, 1.0, off)
            })
            .fold(0.0, f32::max);
        (BEHIND + caves) * smoothstep(FACED.1, FACED.0, x.abs())
    }

    /// The level ground the lighthouse and its buildings stand on.
    pub fn pad(&self) -> f32 {
        WATER_LEVEL + TOP.0 + 1.0
    }

    /// The plateau's height at `p`, `inland` metres behind the shore line,
    /// given the height `land` without the Reefs, which shows only inland.
    pub fn plateau(&self, p: Vec2, inland: f32, land: f32) -> f32 {
        let rolls = 0.8 * self.n(p, 40.0, 4.0);
        let follow = smoothstep(OWN.0, OWN.1, inland);
        let mut top = 0.0;
        if follow < 1.0 {
            let own = WATER_LEVEL + RIM + ROLLING * self.n(p, 85.0, 17.0);
            top += (own + rolls) * (1.0 - follow);
        }
        if follow > 0.0 {
            let land = land.clamp(WATER_LEVEL + TOP.0, WATER_LEVEL + TOP.1);
            top += (land + rolls) * follow;
        }
        let from_light = p.distance(self.light);
        if from_light < PAD.1 {
            top = (self.pad()).lerp(top, smoothstep(PAD.0, PAD.1, from_light));
        }
        top
    }

    /// The sea floor where the shore is `inland` metres away (negative).
    fn sea_floor(&self, p: Vec2, inland: f32) -> f32 {
        WATER_LEVEL - FOOT - (DEEP - FOOT) * smoothstep(0.0, SHELF, -inland)
            + 1.2 * self.n(p, 25.0, 3.0)
    }

    /// The cove's beach at `p`, unless the plateau or the sea floor is in
    /// its way.
    fn beach(&self, p: Vec2, inland: f32) -> f32 {
        let grade = if inland > 0.0 { BEACH_UP } else { BEACH_DOWN };
        WATER_LEVEL + 0.3 + inland * grade + 0.25 * self.n(p, 9.0, 8.0)
    }

    /// How high the rock of the cliff stands at `p` with the plateau at
    /// `top`: it runs down into the sand on both sides of the cove.
    pub fn rock_top(&self, p: Vec2, inland: f32, top: f32) -> f32 {
        let cove = self.in_cove(p.x);
        if cove <= 0.0 {
            return top;
        }
        let sunk = self.beach(p, inland).min(top) - 1.6;
        top.lerp(
            sunk,
            smoothstep(0.0, 0.7, cove + 0.12 * self.n(p, 7.0, 18.0)),
        )
    }

    /// The height at `p` in the frame, given the height `land` it would
    /// have without the Reefs.
    pub fn at(&self, p: Vec2, land: f32, layout: &Layout) -> f32 {
        layout.raise(p, self.bare(p, land), self)
    }

    /// The same without what `layout.rs` adds.
    pub fn bare(&self, p: Vec2, land: f32) -> f32 {
        let inland = self.coast(p.x) - p.y;
        let floor = self.sea_floor(p, inland.min(0.0));
        let edge = inland - self.behind(p.x) + 0.5 * self.n(p, 5.0, 5.0);
        // The cliff's step, hidden behind its face of rock.
        let mut cliff = floor;
        let mut top = BROW;
        if edge > 0.0 {
            top = self.plateau(p, inland, land);
            cliff = (WATER_LEVEL - 1.0).lerp(top, smoothstep(0.0, FACE, edge));
        }
        // The cove: a beach of a gentle grade instead.
        let cove = self.in_cove(p.x);
        if cove > 0.0 {
            let beach = self.beach(p, inland).min(top).max(floor);
            cliff.lerp(beach, cove)
        } else {
            cliff
        }
    }

    /// What covers the ground at `p`, `y` high.
    pub fn cover(&self, p: Vec2, y: f32, layout: &Layout) -> Cover {
        let above = y - WATER_LEVEL;
        let inland = self.coast(p.x) - p.y;
        let cove = self.in_cove(p.x);
        let (broad, fine) = (self.n(p, 11.0, 26.0), self.n(p, 3.2, 27.0));
        let patch = 0.65 * broad + 0.35 * fine;
        let shore = smoothstep(3.6, 1.6, above + 0.5 * patch);

        // The beach: sand, a bank of shingle the storms threw up, stones to
        // its sides, and below the water rock among the sand.
        let sides = smoothstep(0.75, 0.25, cove + 0.2 * patch);
        let bank =
            smoothstep(1.3, 1.9, above + 0.35 * patch) * smoothstep(3.3, 2.3, above + 0.35 * patch);
        let bed = smoothstep(-0.7, -1.8, above) * smoothstep(0.0, 0.35, patch);
        let shingle = (bank * (0.55 + 0.7 * patch)).max(sides).max(bed) * shore;
        // A dark wet strip as far as the waves run up, and a line of weed
        // at its upper edge.
        let run = above + 0.22 * patch;
        let strip = smoothstep(-0.5, -0.1, run) * smoothstep(0.85, 0.5, run);
        let wrack = smoothstep(0.86, 0.96, run)
            * smoothstep(1.2, 1.06, run)
            * smoothstep(-0.25, 0.15, fine);

        // Where the plateau breaks off: bare rock comes through the turf.
        let brow = smoothstep(
            self.behind(p.x) + 17.0,
            self.behind(p.x) + 3.0,
            inland + 7.0 * patch,
        );
        let outcrop = brow * smoothstep(-0.2, 0.3, patch) + smoothstep(0.38, 0.5, broad) * 0.7;
        let high = smoothstep(2.5, 5.0, above) * smoothstep(110.0, 50.0, inland);
        // The banks beside the cove are turf held by ribs of rock.
        let banks = smoothstep(0.02, 0.2, cove) * smoothstep(0.98, 0.7, cove);

        let (pier, path) = layout.trodden(p, self);
        let flank = layout.pier.flank(p) * (1.0 - pier);
        let road = layout.road.wear(p, patch * 1.6);
        Cover {
            sand: shore * cove,
            rock: (shingle.max(shore * (1.0 - cove)))
                .max(high * outcrop.min(1.0) * 0.9)
                .max(flank)
                .clamp(0.0, 0.95),
            wet: (strip * 0.55).max(wrack * 0.8) * cove * (1.0 - pier) * (1.0 - flank),
            grass: high.max(banks)
                * smoothstep(1.8, 3.4, above)
                * smoothstep(0.45, -0.05, patch)
                * 0.92,
            earth: ((pier * 0.55).max(path) * (0.85 + 0.15 * patch)).max(road.bare * 0.9),
            gravel: pier * (0.5 + 0.14 * patch) * (1.0 - 0.7 * road.bare),
            tufts: road.middle * smoothstep(-0.25, 0.3, patch) * (1.0 - pier.max(path)) * 0.6,
            churned: road.rut * (0.78 + 0.3 * patch).min(0.95),
        }
    }
}
