//! Rest sites: a lay-by with picnic tables beside some roads, on a straight
//! and nearly level stretch, where the land falls away on that side: the
//! higher above its surroundings, the likelier. Chosen from the road itself
//! and the land, like ramp trucks. The road's points carry how much of the
//! lay-by is beside them (`RoadPoint::rest`), and the ground there is
//! levelled to the road.

use bevy::prelude::*;

use super::{HALF_WIDTH, RoadPoint, RoadSegment, SHOULDER, railings::right, ramps::mix, strip};
use crate::terrain::{Site, TerrainHeight, height::WATER_LEVEL, sites::PAD_BLEND, smoothstep};

/// How far from the road's middle the paving reaches, and the level ground.
const PARKING: f32 = 11.5;
pub(super) const WIDTH: f32 = 20.0;
/// How far past that the land is blended into it.
const BLEND: f32 = 14.0;
/// Road points (4 m apart) on each side of its middle along which it has its
/// full width, and over which it narrows down to nothing.
const HALF: usize = 7;
const TAPER: usize = 5;
const REACH: usize = HALF + TAPER;
/// Road points kept clear at each end of a road.
const END_CLEAR: usize = 40;
/// Most the stretch's points may stray from its chord, sideways and up or
/// down, in metres, and its steepest grade.
const STRAY: f32 = 2.5;
const BUMP: f32 = 0.35;
const GRADE: f32 = 0.035;
/// Most the land beside the road may lie above and below it.
const ABOVE: f32 = 2.0;
const BELOW: f32 = 7.0;
/// How many of a road's highest spots have their view judged.
const JUDGED: usize = 8;
/// How far below a spot the land around its open side lies on average, in
/// metres, for a fine view.
const FINE_VIEW: f32 = 9.0;
/// The same for any rest site.
const LEAST_VIEW: f32 = 1.5;
/// Percent of roads that get a rest site: with a fine view, and without.
const CHANCE: [u64; 2] = [90, 25];
/// Farmland has fields there.
const FARMED: f32 = 0.2;

/// A rest site: the point of the road's middle it is centred on, and unit
/// vectors along the road and out to its side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    pub middle: Vec3,
    pub along: Vec2,
    pub out: Vec2,
}

impl Rest {
    /// The world point `out` metres from the road's middle and `along` metres
    /// along it, on the local X axis of things that face it.
    pub fn world(&self, along: f32, out: f32) -> Vec2 {
        self.middle.xz() + self.side() * along + self.out * out
    }

    /// The local X axis of things that face the road.
    fn side(&self) -> Vec2 {
        self.out.perp()
    }

    /// The yaw of things there that face the road (+Z).
    pub fn yaw(&self) -> f32 {
        (-self.out.x).atan2(-self.out.y)
    }

    /// Whether `at` is on it, `margin` metres included.
    pub fn covers(&self, at: Vec2, margin: f32) -> bool {
        let offset = at - self.middle.xz();
        offset.dot(self.along).abs() < REACH as f32 * 4.0 + margin
            && (-margin..WIDTH + margin).contains(&offset.dot(self.out))
    }

    /// The corners of the square around all of it.
    pub(super) fn bounds(&self) -> (Vec2, Vec2) {
        let reach = REACH as f32 * 4.0 + 8.0;
        (self.middle.xz() - reach, self.middle.xz() + reach)
    }
}

/// The rest site's ground at a point.
#[derive(Clone, Copy, Debug)]
pub struct LayBy(strip::Strip);

impl LayBy {
    /// How far from a road its lay-by shapes the ground.
    pub(super) const REACH: f32 = WIDTH + BLEND;

    pub(super) fn among(segments: &[RoadSegment], point: Vec2) -> Option<Self> {
        strip::among(segments, point, Self::REACH, |road| road.rest).map(Self)
    }

    /// `ground` levelled to the road.
    pub fn shape(&self, ground: f32) -> f32 {
        let edge = HALF_WIDTH + SHOULDER;
        let level = smoothstep(edge - 0.5, edge + 0.7, self.0.distance)
            * smoothstep(Self::REACH, WIDTH, self.0.distance)
            * smoothstep(0.0, 0.6, self.0.amount);
        ground + (self.0.road - ground) * level
    }

    /// How much of the ground is paved, 0 to 1.
    pub fn paving(&self) -> f32 {
        let wide = HALF_WIDTH + (PARKING - HALF_WIDTH) * smoothstep(0.1, 1.0, self.0.amount);
        smoothstep(wide + 0.5, wide - 0.5, self.0.distance) * smoothstep(0.0, 0.1, self.0.amount)
    }

    /// How trodden the ground between the paving and the edge is, 0 to 1: the
    /// tables stand there, so no tall grass may.
    pub fn trodden(&self) -> f32 {
        smoothstep(0.2, 0.9, self.0.amount)
            * smoothstep(WIDTH - 1.0, WIDTH - 3.0, self.0.distance)
            * smoothstep(HALF_WIDTH, HALF_WIDTH + SHOULDER, self.0.distance)
    }

    /// Whether props must keep off.
    pub fn clear(&self) -> bool {
        self.0.amount > 0.05 && self.0.distance < WIDTH + 1.0
    }
}

/// Lays the rest site of the road through `points`, if it gets one, away
/// from the `sites` at its ends and its ramp truck at `ramp`.
pub(super) fn lay(
    points: &mut [RoadPoint],
    sites: &[&Site],
    ramp: Option<Vec2>,
    height: &TerrainHeight,
) -> Option<Rest> {
    let ends = [points.first()?, points.last()?].map(|end| {
        let at = end.position;
        u64::from(at.x.to_bits()) << 32 | u64::from(at.y.to_bits())
    });
    let dice = mix(mix(ends[0]) ^ ends[1] ^ 0x2E57) % 100;
    if dice >= CHANCE[0] || points.len() < 2 * (END_CLEAR + REACH) {
        return None;
    }
    let mut spots: Vec<usize> = (END_CLEAR..points.len() - END_CLEAR)
        .filter(|&i| flat(&points[i - REACH..=i + REACH]))
        .filter(|&i| {
            let at = points[i].position;
            ramp.is_none_or(|foot| foot.distance(at) > 110.0)
                && sites
                    .iter()
                    .all(|site| site.center.distance(at) > site.radius() + PAD_BLEND + 60.0)
        })
        .collect();
    spots.sort_by(|a, b| points[*b].height.total_cmp(&points[*a].height));
    let mut judged: Vec<usize> = Vec::new();
    for spot in spots {
        if judged.iter().all(|other| other.abs_diff(spot) > 2 * HALF) {
            judged.push(spot);
        }
        if judged.len() == JUDGED {
            break;
        }
    }
    let (view, i, sign) = judged
        .into_iter()
        .flat_map(|i| [(i, 1.0), (i, -1.0)])
        .filter_map(|(i, sign)| Some((view(points, i, sign, height)?, i, sign)))
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    if view < LEAST_VIEW || dice >= CHANCE[usize::from(view < FINE_VIEW)] {
        return None;
    }
    for (j, point) in points.iter_mut().enumerate() {
        let past = j.abs_diff(i).saturating_sub(HALF) as f32;
        point.rest = sign * (1.0 - past / TAPER as f32).max(0.0);
    }
    let out = right(points, i) * sign;
    Some(Rest {
        middle: points[i].position.extend(points[i].height).xzy(),
        along: out.perp(),
        out,
    })
}

/// Whether a stretch of road is straight and level enough.
fn flat(stretch: &[RoadPoint]) -> bool {
    let (first, last) = (stretch[0], stretch[stretch.len() - 1]);
    let chord = last.position - first.position;
    let length = chord.length().max(1.0);
    let rise = last.height - first.height;
    rise.abs() < GRADE * length
        && stretch.iter().all(|point| {
            let offset = point.position - first.position;
            let along = offset.dot(chord) / (length * length);
            !point.bridge
                && point.canal == 0.0
                && point.in_the_open()
                && (offset.perp_dot(chord) / length).abs() < STRAY
                && (point.height - first.height - rise * along).abs() < BUMP
        })
}

/// How far the land lies below the road over there, on average, on the
/// side `sign` of point `i`, less so behind trees; `None` where there is no
/// room for a lay-by.
fn view(points: &[RoadPoint], i: usize, sign: f32, height: &TerrainHeight) -> Option<f32> {
    let here = points[i];
    let out = right(points, i) * sign;
    let raw = |at: Vec2| height.raw(at.x, at.y);
    let room = [-(REACH as f32) * 3.5, 0.0, REACH as f32 * 3.5]
        .into_iter()
        .flat_map(|along| [10.0, WIDTH].map(|away| here.position + out * away + out.perp() * along))
        .all(|at| {
            (here.height - BELOW..here.height + ABOVE).contains(&raw(at))
                && !height.near_water(at, 12.0)
                && height.farmland_at(at) < FARMED
                && height.town_near(at).is_none()
                && !height.railways.near(at, 14.0, height)
        });
    if !room || here.height < WATER_LEVEL + 4.0 {
        return None;
    }
    let mut drop = 0.0;
    for turn in [-0.8, 0.0, 0.8] {
        for away in [70.0, 160.0, 320.0] {
            let at = here.position + Vec2::from_angle(turn).rotate(out) * away;
            drop += here.height - raw(at).max(WATER_LEVEL);
        }
    }
    let near = here.position + out * 50.0;
    let trees = height.biomes.params(near.x, near.y).tree_density;
    Some(drop / 9.0 - 8.0 * trees)
}
