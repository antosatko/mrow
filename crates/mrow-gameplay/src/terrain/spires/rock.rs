//! One rock formation as a solid (a signed distance), so it can overhang,
//! arch over the road and be hollowed by it.

use bevy::prelude::*;

use super::{
    course::Course,
    noise::{Field, lerp, smooth_max, smooth_min},
    surface::Solid,
};
use crate::terrain::{WATER_LEVEL, smoothstep};

/// Rock starts this far under the sea.
const FOOT: f32 = WATER_LEVEL - 11.0;
/// The most weathering takes off a face, and the most it adds, in metres.
const WORN: (f32, f32) = (7.0, 8.0);

/// A jointed pillar: straight broken faces around a centre.
#[derive(Clone, Debug)]
pub(super) struct Column {
    pub at: Vec2,
    pub r: f32,
    pub top: f32,
    /// How far the top leans from the foot.
    pub lean: Vec2,
    /// The way each face looks, and its distance as a share of `r`.
    pub faces: Vec<(Vec2, f32)>,
    /// Radius at the top as a share of that at the foot.
    pub taper: f32,
}

/// A natural arch from `a` to `b`, or a hole when cut out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Span {
    pub a: Vec3,
    pub b: Vec3,
    pub rise: f32,
    pub thick: f32,
}

#[derive(Clone, Debug)]
pub(super) struct Rock {
    /// A long cliff rather than a stack: weathered in coarser shapes.
    pub cliff: bool,
    pub columns: Vec<Column>,
    pub arches: Vec<Span>,
    pub holes: Vec<Span>,
    /// Edge of a cell of its finest mesh, in metres.
    pub cell: f32,
    pub min: Vec3,
    pub max: Vec3,
}

pub(super) struct Grain {
    pub coarse: Field,
    pub joints: Field,
    pub fine: Field,
}

impl Grain {
    pub fn new(seed: u32) -> Self {
        Self {
            coarse: Field::new(seed.wrapping_add(31)),
            joints: Field::new(seed.wrapping_add(32)),
            fine: Field::new(seed.wrapping_add(33)),
        }
    }
}

/// The road over one upright line, so a column of cells asks once.
#[derive(Clone, Copy)]
pub(super) struct Over {
    distance: f32,
    y: f32,
    half: f32,
}

/// A rock where it stands, by the road that may hollow it.
pub(super) struct Standing<'a> {
    pub rock: &'a Rock,
    pub course: &'a Course,
    pub grain: &'a Grain,
}

impl Solid for Standing<'_> {
    type Upright = Option<Over>;

    fn bounds(&self) -> (Vec3, Vec3) {
        (self.rock.min, self.rock.max)
    }

    fn upright(&self, at: Vec2) -> Option<Over> {
        Rock::over(self.course, self.grain, at)
    }

    fn distance(&self, p: Vec3, over: Option<Over>) -> f32 {
        self.rock.solid(p, over, self.grain)
    }

    fn settled(&self, p: Vec3, reach: f32) -> Option<bool> {
        self.rock.settled(p, reach)
    }
}

impl Rock {
    pub fn new(columns: Vec<Column>, arches: Vec<Span>, holes: Vec<Span>, cell: f32) -> Self {
        let mut min = Vec3::new(f32::MAX, FOOT, f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        let mut grow = |at: Vec2, y: f32, r: f32| {
            min = min.min(Vec3::new(at.x - r, FOOT, at.y - r));
            max = max.max(Vec3::new(at.x + r, y, at.y + r));
        };
        for c in &columns {
            let r = c.r * 1.3 + 5.0;
            grow(c.at, c.top + 5.0, r);
            grow(c.at + c.lean, c.top + 5.0, r);
        }
        for s in &arches {
            let r = s.thick * 1.6 + 4.0;
            grow(s.a.xz(), s.a.y.max(s.b.y) + s.rise + r, r);
            grow(s.b.xz(), s.a.y, r);
        }
        Self {
            cliff: false,
            columns,
            arches,
            holes,
            cell,
            min,
            max,
        }
    }

    /// Whether `at` is over its bounds, `margin` metres included.
    pub fn holds(&self, at: Vec2, margin: f32) -> bool {
        at.cmpgt(self.min.xz() - margin).all() && at.cmplt(self.max.xz() + margin).all()
    }

    /// About how far a place at sea level is from the rock's side.
    pub fn from_side(&self, at: Vec2) -> f32 {
        (self.columns.iter())
            .map(|c| at.distance(c.at) - c.r)
            .fold(f32::MAX, f32::min)
    }

    /// The top of the highest column over `at`, without what juts out.
    pub fn top(&self, at: Vec2) -> Option<f32> {
        (self.columns.iter())
            .filter(|c| at.distance(c.at) < c.r)
            .map(|c| c.top)
            .max_by(f32::total_cmp)
    }

    /// The road over `at`, if it runs close enough to hollow the rock.
    pub fn over(course: &Course, grain: &Grain, at: Vec2) -> Option<Over> {
        course.near(at, 16.0).map(|near| Over {
            distance: near.distance,
            y: near.y,
            half: 7.4 + grain.coarse.flat(at, 15.0, 4.0) * 1.3,
        })
    }

    /// Signed distance to the rock, negative inside; only roughly a
    /// distance.
    pub fn solid(&self, p: Vec3, over: Option<Over>, grain: &Grain) -> f32 {
        let mut d = self.plain(p);
        let big = self.coarseness();
        if d < WORN.0 * big && d > -WORN.1 * big {
            d += self.weathering(p, grain);
        }
        for hole in &self.holes {
            d = smooth_max(d, -hole.distance(p, 0.62), 2.5);
        }
        if let Some(over) = over {
            // The road keeps its room: rock over it becomes an overhang.
            let h = p.y - over.y;
            if h > -2.0 {
                let room = (over.distance - over.half)
                    .max(h - 9.5 + over.distance * over.distance * 0.035)
                    .max(-1.2 - h);
                d = smooth_max(d, -room, 1.6);
            }
        }
        d
    }

    /// Whether every point within `reach` of `p` is clear of the surface:
    /// `Some(true)` all inside, `Some(false)` all outside.
    pub fn settled(&self, p: Vec3, reach: f32) -> Option<bool> {
        let d = self.plain(p);
        let (big, reach) = (self.coarseness(), reach * 1.3);
        if d > WORN.0 * big + reach {
            Some(false)
        } else if d < -WORN.1 * big - reach
            && (self.holes.iter()).all(|hole| hole.distance(p, 0.62) > reach + 3.0)
            // The road may hollow it anywhere low down.
            && p.y - reach > WATER_LEVEL + 45.0
        {
            Some(true)
        } else {
            None
        }
    }

    fn coarseness(&self) -> f32 {
        if self.cliff { 1.9 } else { 1.0 }
    }

    /// The columns and arches before time has worn them.
    fn plain(&self, p: Vec3) -> f32 {
        let y = p.y;
        let mut d = f32::MAX;
        for c in &self.columns {
            let share = ((y - WATER_LEVEL) / (c.top - WATER_LEVEL)).clamp(0.0, 1.0);
            let q = p.xz() - c.at - c.lean * share;
            let away2 = q.length_squared();
            // Too far to matter to what the others make.
            if away2.sqrt() - c.r * 1.25 > d + 4.0 {
                continue;
            }
            let mut side = f32::MIN;
            for (face, far) in &c.faces {
                side = smooth_max(side, q.dot(*face) - c.r * far, 1.4);
            }
            // Narrower upward, spreading under water, and gnawed by the
            // waves just above it.
            let slim = lerp(1.0, c.taper, share * (0.45 + 0.55 * share));
            side += c.r * (1.0 - slim);
            side -= (WATER_LEVEL - y).clamp(0.0, 16.0) * 0.35;
            let bite = smoothstep(WATER_LEVEL - 1.5, WATER_LEVEL + 1.0, y)
                * smoothstep(WATER_LEVEL + 7.0, WATER_LEVEL + 2.0, y);
            side += bite * (0.8 + c.r * 0.05).min(2.4);
            // A crown that domes over.
            let crown = y - c.top + away2 / c.r * 0.22;
            d = smooth_min(d, smooth_max(side, crown, 3.0), 1.0);
        }
        for arch in &self.arches {
            d = smooth_min(d, arch.distance(p, 1.0), 7.0);
        }
        d
    }

    /// What time does to the faces: bulges, upright joints, beds that stand
    /// out as ledges, and chips.
    fn weathering(&self, p: Vec3, grain: &Grain) -> f32 {
        let big = self.coarseness();
        let bulge = grain.coarse.solid(p / (Vec3::new(19.0, 24.0, 19.0) * big)) * 3.0 * big;
        let flute = grain
            .joints
            .solid(p / Vec3::new(6.5 * big, 55.0, 6.5 * big));
        // Joints: deep narrow clefts where the flutes cross zero.
        let cleft = (1.0 - flute.abs() * 7.0).max(0.0) * 2.1 * big;
        // Beds of uneven thickness, a little tilted.
        let level = p.dot(Vec3::new(0.05, 1.0, -0.03))
            + grain.coarse.solid(p / 60.0) * 9.0
            + grain.joints.solid(p / Vec3::new(21.0, 40.0, 21.0)) * 5.0;
        let bed = level / (6.2 * big);
        let index = bed.floor();
        // Some beds hardly show, and none runs all the way round.
        let hard = smoothstep(
            0.02,
            0.45,
            grain.fine.solid(Vec3::new(index * 0.73, 7.7, 0.3)).abs(),
        );
        let part_way = smoothstep(
            -0.18,
            0.30,
            (grain.joints).solid(Vec3::new(p.x / 27.0, index * 1.37, p.z / 27.0)),
        );
        let strength = 0.12 + 1.05 * hard * part_way;
        let part = bed - index;
        // Each bed swells toward its top, then steps back.
        let ledge = (0.5 - part * (1.0 - smoothstep(0.86, 1.0, part))) * 2.5 * strength * big;
        let chips = grain.fine.solid(p / Vec3::new(2.7, 2.2, 2.7)) * 0.55;
        bulge + flute * 1.1 + cleft + ledge + chips
    }
}

impl Span {
    fn distance(&self, p: Vec3, squash: f32) -> f32 {
        let along = (self.b - self.a).xz();
        let t = ((p - self.a).xz().dot(along) / along.length_squared().max(1e-3)).clamp(0.0, 1.0);
        let center = self.a.lerp(self.b, t) + Vec3::Y * self.rise * 4.0 * t * (1.0 - t);
        let mid = (2.0 * t - 1.0).powi(2);
        ((p - center) * Vec3::new(1.0, squash, 1.0)).length() - self.thick * (1.0 + 0.45 * mid)
    }
}
