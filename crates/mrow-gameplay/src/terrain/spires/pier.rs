//! The pier on one of the Spires' shores: where it runs out to deep water,
//! and the track that leads down to it from the sea road.

use bevy::prelude::*;

use super::{
    Crossing,
    course::{Course, REACH},
    ground::Ground,
    noise::{lerp, smooth_max},
};
use crate::terrain::{WATER_LEVEL, smoothstep};

/// Length of each of its halves, as modelled (`tools/blender_pier.py`).
pub(super) const HALF: f32 = 40.0;
const LONG: f32 = HALF * 2.0;
/// The deck's height.
pub(super) const DECK: f32 = WATER_LEVEL + 2.6;
/// Half the width of the landing place at its end, and how long that is.
const LANDING: (f32, f32) = (8.0, 13.0);
/// Half the width of the pier and of its track.
const WIDE: f32 = 3.3;
/// How far to each side the sea is kept open for a ship.
const BERTH: f32 = 34.0;
/// Nothing of it is farther than this from its root.
const NEAR: f32 = LONG + 80.0;

pub(super) struct Pier {
    /// Where the deck leaves the shore, and the way it runs.
    pub root: Vec2,
    pub way: Vec2,
    /// The track from the road down to the root, with its heights.
    track: Vec<Vec3>,
}

impl Pier {
    /// The spot, of many beside the road at both shores, with the deepest
    /// water and the most room.
    pub fn new(course: &Course, ground: &Ground) -> Option<Self> {
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for end in [1.0, -1.0] {
            for side in [1.0, -1.0] {
                for (away, turn) in [
                    (52.0, 0.3),
                    (52.0, 0.5),
                    (66.0, 0.15),
                    (66.0, 0.4),
                    (80.0, 0.1),
                    (80.0, 0.3),
                ] {
                    // Down the beach to where it is as high as the deck.
                    let root = (0..40)
                        .map(|i| 868.0 - i as f32 * 2.5)
                        .map(|z| Vec2::new(course.x_at(z * end) + side * away, z * end))
                        .find(|&at| ground.inland(at) < 7.5);
                    let Some(root) = root.filter(|&at| ground.inland(at) > 4.0) else {
                        continue;
                    };
                    let way = Vec2::new(side * f32::sin(turn), -end * f32::cos(turn));
                    let at = |d: f32| root + way * d;
                    let afloat = (4..=11).all(|i| ground.inland(at(i as f32 * 10.0)) < -2.0);
                    let room = (0..=10)
                        .filter_map(|i| course.near(at(i as f32 * 10.0), 100.0))
                        .map(|near| near.distance)
                        .fold(100.0, f32::min);
                    if !afloat || room < 44.0 {
                        continue;
                    }
                    let fit = room * 0.5 - ground.inland(at(LONG)).max(-60.0);
                    if best.is_none_or(|(least, ..)| fit > least) {
                        best = Some((fit, root, way));
                    }
                }
            }
        }
        let (_, root, way) = best?;
        Some(Self {
            root,
            way,
            track: track(course, root, way),
        })
    }

    /// Where along the pier `at` is, and how far to its side.
    fn along(&self, at: Vec2) -> (f32, f32) {
        let away = at - self.root;
        (away.dot(self.way), away.perp_dot(self.way).abs())
    }

    fn near(&self, at: Vec2) -> bool {
        at.distance_squared(self.root) < NEAR * NEAR
    }

    /// How far `at` is from the middle of the track, and its height there.
    fn track_at(&self, at: Vec2) -> (f32, f32) {
        let mut best = (f32::MAX, 0.0);
        for pair in self.track.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (from, along) = (a.xz(), b.xz() - a.xz());
            let t = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            let away = at.distance(from + along * t);
            if away < best.0 {
                best = (away, lerp(a.y, b.y, t));
            }
        }
        best
    }

    /// Shapes the land, `y` high at `at`, for the pier and its track.
    /// `road` is how far the road is.
    pub fn shape(&self, at: Vec2, y: f32, road: f32) -> f32 {
        if !self.near(at) {
            return y;
        }
        let (along, aside) = self.along(at);
        let mut y = y;
        if along > -10.0 {
            // Deep water about it, and only beach under it.
            let bed = DECK - 0.7 - along.max(0.0) * 0.3;
            let open = smoothstep(BERTH + 16.0, BERTH, aside)
                * smoothstep(LONG + 50.0, LONG + 20.0, along)
                * smoothstep(-2.0, 8.0, along);
            y = lerp(y, y.min(bed), open);
        }
        let (away, level) = self.track_at(at);
        if away < 24.0 {
            let clear = smoothstep(5.6, 7.6, road);
            // A bank where the land falls away beside it.
            let bank = smooth_max(y, level - 0.1 - (away - WIDE - 1.0).max(0.0) * 0.6, 0.6);
            y = lerp(y, bank, clear);
            y = lerp(
                y,
                level - 0.05,
                clear * smoothstep(WIDE + 6.0, WIDE + 0.6, away),
            );
        }
        y
    }

    /// How worn the ground is at `at` by what goes to the pier, 0 to 1.
    pub fn trodden(&self, at: Vec2) -> f32 {
        if !self.near(at) {
            return 0.0;
        }
        smoothstep(WIDE + 1.2, WIDE - 0.6, self.track_at(at).0)
    }

    /// Whether `at` is within `margin` of its deck, landing or track.
    pub fn takes(&self, at: Vec2, margin: f32) -> bool {
        if !self.near(at) {
            return false;
        }
        let (along, aside) = self.along(at);
        let half = if along > LONG - LANDING.1 {
            LANDING.0
        } else {
            WIDE
        };
        (along > -5.0 && along < LONG + margin && aside < half + margin)
            || self.track_at(at).0 < WIDE + margin
    }

    /// Whether a rock `r` wide at `at` would stand in a ship's way.
    pub fn blocks(&self, at: Vec2, r: f32) -> bool {
        let (along, aside) = self.along(at);
        along > -20.0 && along < LONG + 60.0 + r && aside < BERTH + 8.0 + r
    }

    /// The deck's height at `at`, if it is over that.
    pub fn deck(&self, at: Vec2) -> Option<f32> {
        let (along, aside) = self.along(at);
        let landing = along > LONG - LANDING.1;
        let half = if landing { LANDING.0 } else { WIDE };
        ((0.0..LONG).contains(&along) && aside < half).then_some(DECK)
    }
}

/// The way down from the road, leaving it toward the sea and coming to
/// `root` along the pier.
fn track(course: &Course, root: Vec2, way: Vec2) -> Vec<Vec3> {
    let z = (root.y.abs() + 58.0).min(918.0).min(REACH) * root.y.signum();
    let start = (course.points.iter())
        .min_by(|a, b| (a.at.y - z).abs().total_cmp(&(b.at.y - z).abs()))
        .copied()
        .unwrap_or(course.points[0]);
    let (a, d) = (start.at, root + way * 1.5);
    // The road's own way, if that leads toward the sea here.
    let out = start.ahead * start.ahead.dot(way).signum();
    let side = (root - start.at).normalize_or(way);
    let b = a + (out + side * 0.8).normalize() * 26.0;
    let c = d - way * 26.0;
    const COUNT: usize = 28;
    (0..=COUNT)
        .map(|i| {
            let t = i as f32 / COUNT as f32;
            let u = 1.0 - t;
            let at = a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t;
            let y = lerp(start.y, DECK, smoothstep(0.08, 0.94, t));
            at.extend(y).xzy()
        })
        .collect()
}

/// How far off the end of the pier ships lie, nearest first, and the clear
/// water about them.
const OFFING: (f32, f32) = (85.0, 485.0);
const CLEAR: f32 = 11.0;

impl Crossing {
    /// Deep water off the pier in the world where ships have room, in sight
    /// of its end if they can be, and the way from there to it. `hulls` are
    /// the places they fill: how far to the right of that way, and along it.
    pub(crate) fn offing(&self, hulls: &[Vec2]) -> Option<(Vec2, Vec2)> {
        let body = self.body();
        let pier = body.pier.as_ref()?;
        let end = pier.root + pier.way * LONG;
        let rock = |at: Vec2, margin: f32| {
            (body.layout.rocks.iter())
                .any(|rock| rock.holds(at, margin) && rock.from_side(at) < margin)
        };
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        for ring in 0..=25 {
            let off = lerp(OFFING.0, OFFING.1, ring as f32 / 25.0);
            for step in -12..=12 {
                let turn = step as f32 * 0.12;
                let way = Vec2::from_angle(turn).rotate(pier.way);
                let at = end + way * off;
                let hidden = (1..20).any(|i| rock(end.lerp(at, i as f32 / 20.0), 4.0));
                let cost = off + turn.abs() * 40.0 + if hidden { 400.0 } else { 0.0 };
                if best.is_some_and(|(least, ..)| least <= cost) {
                    continue;
                }
                let back = -way;
                let fits = hulls.iter().all(|hull| {
                    let at = at + back.perp() * hull.x + back * hull.y;
                    !rock(at, CLEAR)
                        && self.course.near(at, 24.0).is_none()
                        && self.ground_at(at) < WATER_LEVEL - 3.0
                });
                if fits {
                    best = Some((cost, at, back));
                }
            }
        }
        let (_, at, back) = best?;
        Some((self.to_world(at), self.turned(back)))
    }
}
