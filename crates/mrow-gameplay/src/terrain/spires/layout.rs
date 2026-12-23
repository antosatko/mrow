//! Where rock stands: gates, arches and galleries along the tight beats, a
//! centrepiece in each lagoon, cliffs with falls, loose clusters in the
//! open, and the long dark walls that frame it all.

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::{
    course::{Beat, Course, REACH},
    noise::{Field, between, lerp},
    pier::Pier,
    rock::{Column, Rock, Span},
};
use crate::terrain::{SplitMix, WATER_LEVEL, smoothstep};

/// A waterfall wanted from a rock toward a point on the road.
pub(super) struct Spring {
    pub rock: usize,
    pub toward: Vec2,
    pub width: f32,
    /// Whether a cave is hidden behind it, with something in it.
    pub cave: bool,
}

impl Spring {
    /// The column of `rock` the water comes over: the one nearest to who
    /// looks.
    pub fn column<'a>(&self, rock: &'a Rock) -> Option<&'a Column> {
        (rock.columns.iter())
            .filter(|column| column.top > rock.max.y * 0.45)
            .min_by(|a, b| {
                let away = |at: Vec2| at.distance_squared(self.toward);
                away(a.at).total_cmp(&away(b.at))
            })
    }
}

#[derive(Default)]
pub(super) struct Layout {
    pub rocks: Vec<Rock>,
    pub springs: Vec<Spring>,
}

impl Layout {
    pub fn new(seed: u32, course: &Course, pier: Option<&Pier>) -> Self {
        let mut layout = Self::default();
        for (i, stretch) in course.stretches.iter().enumerate() {
            let rng = &mut SplitMix::new(seed, IVec2::new(100 + i as i32, 0));
            let (from, to) = (stretch.from, stretch.to);
            let share = |t: f32| lerp(from, to, t);
            match stretch.beat {
                Beat::Shore => {}
                Beat::Slot => layout.gate(course, rng, from, to, 8.5),
                Beat::Gallery => {
                    layout.gate(course, rng, from, to, 9.0);
                    let side = either(rng);
                    let mut s = from + 30.0;
                    while s < to - 25.0 {
                        let r = between(rng, 17.0, 22.0);
                        // Its side reaches over the road, which hollows it.
                        layout.beside(course, rng, s, side * (r * 0.92 - 5.0), r, 62.0);
                        s += r * 1.25;
                    }
                }
                Beat::Arch => {
                    layout.arch(course, rng, share(0.28), 1.0);
                    layout.arch(course, rng, share(0.78), 1.35);
                    layout.gate(course, rng, from, to, 10.0);
                }
                Beat::Lagoon => {
                    // Off the outside of the bend, so it stands ahead, with
                    // its window lined up as the road comes in.
                    let mid = course.at(share(0.5));
                    let turn = mid.ahead.perp_dot(course.at(share(0.5) + 60.0).ahead);
                    let side = if turn > 0.0 { -1.0 } else { 1.0 };
                    let from = course.at(share(0.5) - 70.0).at;
                    layout.giant(rng, mid.beside(side * 66.0), from);
                }
                Beat::Falls => {
                    let side = either(rng);
                    let along: Vec<Vec2> = (0..7)
                        .map(|k| {
                            let point = course.at(lerp(from + 15.0, to - 15.0, k as f32 / 6.0));
                            point.beside(side * (74.0 + between(rng, -6.0, 8.0)))
                        })
                        .collect();
                    layout.wall(rng, &along, 30.0, 92.0, 1.3);
                    for k in [0.3, 0.52, 0.74] {
                        layout.springs.push(Spring {
                            rock: layout.rocks.len() - 1,
                            toward: course.at(share(k + between(rng, -0.05, 0.05))).at,
                            width: between(rng, 8.0, 15.0),
                            cave: false,
                        });
                    }
                    layout.cave();
                }
                Beat::Viaduct => {
                    // Pillars on both sides of the piers, some with their
                    // heads just under the deck.
                    let mut s = from + 18.0;
                    let mut side = 1.0;
                    while s < to - 12.0 {
                        let r = between(rng, 9.0, 14.0);
                        let away = r + between(rng, 11.0, 26.0);
                        let top = if rng.unit() < 0.35 {
                            between(rng, 12.0, 22.0)
                        } else {
                            between(rng, 48.0, 92.0)
                        };
                        layout.beside(course, rng, s, side * away, r, top);
                        side = -side;
                        s += between(rng, 26.0, 40.0);
                    }
                }
            }
        }
        layout.frame(seed, course);
        layout.scatter(seed, course);
        if let Some(pier) = pier {
            layout.keep_clear(pier);
        }
        layout
    }

    /// Stacks shoulder to shoulder on both sides of the road.
    fn gate(&mut self, course: &Course, rng: &mut SplitMix, from: f32, to: f32, room: f32) {
        for side in [-1.0, 1.0] {
            let mut s = from + between(rng, 4.0, 24.0);
            while s < to - 8.0 {
                let r = between(rng, 11.0, 19.0);
                let away = r * 1.02 + room + between(rng, -2.5, 5.0);
                let top = between(rng, 38.0, 96.0);
                self.beside(course, rng, s, side * away, r, top);
                s += r * between(rng, 1.5, 2.5);
            }
        }
    }

    fn beside(&mut self, course: &Course, rng: &mut SplitMix, s: f32, away: f32, r: f32, top: f32) {
        let at = course.at(s).beside(away);
        if self.free(at, r * 0.72) {
            self.rocks.push(stack(rng, at, r, top));
        }
    }

    /// Two legs and the span between them, over the road.
    fn arch(&mut self, course: &Course, rng: &mut SplitMix, s: f32, size: f32) {
        let point = course.at(s);
        let mut columns = Vec::new();
        let feet = [-1.0, 1.0].map(|side| {
            let r = between(rng, 13.0, 16.0) * size;
            let at = point.beside(side * (r + 9.0 * size)) + point.ahead * between(rng, -7.0, 7.0);
            let top = between(rng, 46.0, 64.0) * size;
            columns.extend(stack(rng, at, r, top).columns);
            let y = WATER_LEVEL + between(rng, 18.0, 23.0) * size;
            at.extend(y).xzy()
        });
        let span = Span {
            a: feet[0],
            b: feet[1],
            rise: 13.0 * size,
            thick: 5.6 * size,
        };
        let rock = Rock::new(columns, vec![span], Vec::new(), 1.0);
        self.rocks.push(rock);
    }

    /// The tallest thing around, with a window through it to the sea.
    fn giant(&mut self, rng: &mut SplitMix, at: Vec2, road: Vec2) {
        let mut columns = stack(rng, at, 27.0, 118.0).columns;
        let turn = between(rng, 0.0, TAU);
        for k in 0..3 {
            let r = between(rng, 12.0, 17.0);
            let foot = at + Vec2::from_angle(turn + k as f32 * 2.1) * 25.0;
            let top = between(rng, 42.0, 84.0);
            columns.extend(stack(rng, foot, r, top).columns);
        }
        let through = ((road - at).normalize_or(Vec2::X) * 70.0).extend(0.0).xzy();
        let middle = at.extend(WATER_LEVEL + 15.0).xzy();
        let window = Span {
            a: middle - through,
            b: middle + through,
            rise: 0.0,
            thick: 12.0,
        };
        self.rocks
            .push(Rock::new(columns, Vec::new(), vec![window], 1.15));
        self.springs.push(Spring {
            rock: self.rocks.len() - 1,
            toward: road + Vec2::new(30.0, -40.0),
            width: 5.5,
            cave: false,
        });
    }

    /// A cliff of overlapping blocks through `along`.
    fn wall(&mut self, rng: &mut SplitMix, along: &[Vec2], r: f32, top: f32, cell: f32) {
        let mut columns = Vec::new();
        for at in along {
            let r = r * between(rng, 0.85, 1.15);
            let top = top * between(rng, 0.78, 1.18);
            columns.push(column(rng, *at, r, top, 0.72));
            let beside = *at + Vec2::from_angle(between(rng, 0.0, TAU)) * r * 0.7;
            columns.push(column(rng, beside, r * 0.6, top * 0.62, 0.8));
        }
        self.rocks.push(Rock {
            cliff: true,
            ..Rock::new(columns, Vec::new(), Vec::new(), cell)
        });
    }

    /// Hollows the cliff behind the middle one of the last three falls.
    fn cave(&mut self) {
        let Some(index) = self.springs.len().checked_sub(2) else {
            return;
        };
        let spring = &mut self.springs[index];
        let rock = &mut self.rocks[spring.rock];
        let Some(column) = spring.column(rock) else {
            return;
        };
        let out = (spring.toward - column.at).normalize_or(Vec2::X);
        let place = |r: f32| (column.at + out * r).extend(WATER_LEVEL + 3.6).xzy();
        let hollow = Span {
            a: place(column.r * 0.3),
            b: place(column.r * 1.9),
            rise: 0.0,
            thick: 5.2,
        };
        rock.holes.push(hollow);
        spring.cave = true;
        // Wide enough to hide it.
        spring.width = 16.5;
    }

    /// Takes away small rocks where ships come in to `pier`.
    fn keep_clear(&mut self, pier: &Pier) {
        let blocks = |rock: &Rock| {
            let middle = (rock.min + rock.max).xz() / 2.0;
            let r = (rock.max.x - rock.min.x) / 2.0 - 5.0;
            !rock.cliff && rock.arches.is_empty() && pier.blocks(middle, r)
        };
        let mut index = 0;
        let mut moved = Vec::new();
        self.rocks.retain(|rock| {
            let stays = !blocks(rock);
            moved.push(stays.then_some(index));
            index += usize::from(stays);
            stays
        });
        self.springs.retain_mut(|spring| {
            let Some(now) = moved[spring.rock] else {
                return false;
            };
            spring.rock = now;
            true
        });
    }

    /// The Spires' own walls, dark and high, a few hundred metres off.
    fn frame(&mut self, seed: u32, course: &Course) {
        for side in [-1.0f32, 1.0] {
            let rng = &mut SplitMix::new(seed, IVec2::new(900, side as i32));
            let mut z = -REACH + 90.0;
            while z < REACH - 260.0 {
                let long = between(rng, 200.0, 330.0);
                let away = between(rng, 225.0, 330.0);
                let center = (course.points.iter())
                    .filter(|p| (p.at.y - z - long * 0.5).abs() < 240.0)
                    .map(|p| p.at.x * side)
                    .fold(-60.0, f32::max);
                let count = (long / 46.0) as i32;
                let along: Vec<Vec2> = (0..count)
                    .map(|k| {
                        let t = k as f32 / (count - 1) as f32;
                        let out = center + away + (t * 3.1).sin() * 45.0;
                        Vec2::new(out * side + between(rng, -12.0, 12.0), z + long * t)
                    })
                    .collect();
                let top = between(rng, 105.0, 165.0);
                self.wall(rng, &along, 46.0, top, 2.8);
                if rng.unit() < 0.7 {
                    let from = along[along.len() / 2];
                    self.springs.push(Spring {
                        rock: self.rocks.len() - 1,
                        toward: from + Vec2::new(-side * 200.0, between(rng, -30.0, 30.0)),
                        width: between(rng, 10.0, 18.0),
                        cave: false,
                    });
                }
                z += long + between(rng, 50.0, 130.0);
            }
        }
    }

    /// Clusters standing in open water, never where they would close a view
    /// the road opens.
    fn scatter(&mut self, seed: u32, course: &Course) {
        const CELL: f32 = 58.0;
        let crowd = Field::new(seed.wrapping_add(41));
        let half = ((REACH - 200.0) / CELL) as i32;
        for z in -half..=half {
            for x in -2 * half..=2 * half {
                let rng = &mut SplitMix::new(seed, IVec2::new(5000 + x, z));
                let jitter = Vec2::new(between(rng, -0.4, 0.4), between(rng, -0.4, 0.4));
                let at = (Vec2::new(x as f32, z as f32) + jitter) * CELL;
                let Some(near) = course.near(at, 290.0) else {
                    continue;
                };
                let dense = crowd.flat(at, 210.0, 0.4) + 0.12 * (1.0 - near.open);
                if dense + between(rng, -0.12, 0.12) < 0.02 {
                    continue;
                }
                let size = rng.unit().powf(1.5) + 0.25 * smoothstep(0.1, 0.4, dense);
                let r = lerp(7.0, 17.0, size).min(19.0);
                let keep = lerp(14.0, 62.0, near.open);
                if near.distance < keep + r || !self.free(at, r * 1.25) {
                    continue;
                }
                let top = r * between(rng, 2.6, 5.4) + between(rng, 4.0, 20.0);
                let mut rock = stack(rng, at, r, top.min(105.0));
                // Never seen from close by.
                rock.cell = lerp(1.0, 1.9, smoothstep(50.0, 170.0, near.distance));
                self.rocks.push(rock);
            }
        }
    }

    fn free(&self, at: Vec2, r: f32) -> bool {
        (self.rocks.iter()).all(|rock| !rock.holds(at, r) || rock.from_side(at) > r)
    }
}

fn either(rng: &mut SplitMix) -> f32 {
    if rng.unit() < 0.5 { -1.0 } else { 1.0 }
}

/// A stack: a main pillar with lower ones split from its sides.
fn stack(rng: &mut SplitMix, at: Vec2, r: f32, top: f32) -> Rock {
    let taper = between(rng, 0.6, 0.9);
    let mut columns = vec![column(rng, at, r * 0.82, top, taper)];
    let count = 2 + (rng.unit() * 3.0) as i32;
    let turn = between(rng, 0.0, TAU);
    for k in 0..count {
        let angle = turn + (k as f32 + between(rng, -0.25, 0.25)) * TAU / count as f32;
        let small = r * between(rng, 0.38, 0.62);
        let foot = at + Vec2::from_angle(angle) * r * between(rng, 0.55, 0.8);
        let height = top * between(rng, 0.34, 0.86);
        columns.push(column(rng, foot, small, height, taper));
    }
    let cell = if r < 10.0 { 0.85 } else { 1.0 };
    Rock::new(columns, Vec::new(), Vec::new(), cell)
}

fn column(rng: &mut SplitMix, at: Vec2, r: f32, top: f32, taper: f32) -> Column {
    let sides = 5 + (rng.unit() * 3.0) as i32;
    let turn = between(rng, 0.0, TAU);
    let faces = (0..sides)
        .map(|k| {
            let angle = turn + (k as f32 + between(rng, -0.22, 0.22)) * TAU / sides as f32;
            (Vec2::from_angle(angle), between(rng, 0.82, 1.08))
        })
        .collect();
    let lean = top * 0.06;
    Column {
        at,
        r,
        top: WATER_LEVEL + top,
        lean: Vec2::new(between(rng, -lean, lean), between(rng, -lean, lean)),
        faces,
        taper,
    }
}
