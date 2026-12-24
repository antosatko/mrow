//! The swell that runs onto the Reefs. How long a wave takes from the open
//! sea to each spot is worked out once: it slows down over shallows and has
//! to go round rocks, so the crests bend toward the shore and wrap about the
//! stacks. From that, the waves' height anywhere at any time follows
//! (`lift`), the same here and in `environment/sea.wesl`, which draws them.

use bevy::prelude::*;

use super::{WATER_LEVEL, smoothstep};
use crate::terrain::solids::noise::lerp;

/// Seconds from wave to wave. The clock both sides use starts over each
/// hour, so a whole number of these must make one.
pub(crate) const PERIOD: f32 = 6.0;
/// The part of a period after which the crest passes.
pub(crate) const CREST: f32 = 0.42;
/// Metres from one place of the grid to the next, and its size.
const CELL: f32 = 2.5;
const SIZE: (usize, usize) = (385, 161);
/// Its corner in the frame.
const LOW: Vec2 = Vec2::new(-480.0, -72.0);
/// How far inside its edge the waves are full, on the sea's sides.
const FADE: f32 = 70.0;
/// Height of the waves out at sea.
const HIGH: f32 = 0.42;
/// Metres a second waves run, in the deep and at the least; through rock,
/// only so that there is a time everywhere.
const SPEED: (f32, f32) = (6.2, 2.3);
const THROUGH: f32 = 1.4;
/// Cells along the side of a tile of the water's mesh.
const TILE: usize = 32;
/// Metres between places where waves are seen to strike.
const STRIKES_APART: f32 = 6.5;

/// The waves at one place.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Swell {
    /// Seconds a wave needs to get here.
    late: f32,
    /// Height of the waves.
    high: f32,
    /// How much they break, 0 to 1.
    breaking: f32,
    /// Metres to the nearest rock or shore, up to 40 or so.
    away: f32,
    /// The way they run, as long as the seconds they need for a metre.
    way: Vec2,
}

/// Where waves strike rock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strike {
    pub at: Vec2,
    /// Away from the rock.
    pub out: Vec2,
    /// Seconds a wave needs to get here.
    pub late: f32,
    /// How hard, about 0 to 1.
    pub force: f32,
}

/// A tile of the sea's surface: points in the frame, with the waves there.
pub(crate) struct Water {
    pub points: Vec<(Vec2, Swell)>,
    pub indices: Vec<u32>,
}

impl Swell {
    pub fn late(&self) -> f32 {
        self.late
    }

    /// What `sea.wesl` reads: the time and height, then the distance to the
    /// shore and how much they break.
    pub fn packed(&self) -> ([f32; 2], [f32; 2]) {
        ([self.late, self.high], [self.away, self.breaking])
    }

    pub fn way(&self) -> Vec2 {
        self.way
    }
}

/// Which wave has its crest at a place `late` seconds from the sea at time
/// `now`, and how long ago it came, in seconds.
pub(crate) fn wave_at(now: f32, late: f32) -> (f32, f32) {
    let turns = (now - late) / PERIOD - CREST;
    (turns.floor(), (turns - turns.floor()) * PERIOD)
}

/// How big wave `index` is: some come in greater than the rest.
pub(crate) fn size(index: f32) -> f32 {
    0.72 + 0.28 * (index * 2.1 + 2.0 * (index * 0.7).sin()).sin()
}

pub(super) struct Surf {
    cells: Vec<Swell>,
    dry: Vec<f32>,
    pub strikes: Vec<Strike>,
}

fn point(x: usize, z: usize) -> Vec2 {
    LOW + Vec2::new(x as f32, z as f32) * CELL
}

fn id(x: usize, z: usize) -> usize {
    z * SIZE.0 + x
}

/// The least time to every place given how slowly each is crossed, in
/// seconds a metre, from those that already have one (fast sweeping, after
/// Zhao, 2005).
fn sweep(time: &mut [f32], slow: impl Fn(usize) -> f32, fixed: impl Fn(usize) -> bool) {
    let (nx, nz) = SIZE;
    for round in 0..12 {
        let (back_x, back_z) = (round & 1 == 1, round & 2 == 2);
        for j in 0..nz {
            let z = if back_z { nz - 1 - j } else { j };
            for i in 0..nx {
                let x = if back_x { nx - 1 - i } else { i };
                let here = id(x, z);
                if fixed(here) {
                    continue;
                }
                let get = |x: Option<usize>, z: Option<usize>| match (x, z) {
                    (Some(x), Some(z)) if x < nx && z < nz => time[id(x, z)],
                    _ => f32::MAX,
                };
                let a = get(x.checked_sub(1), Some(z)).min(get(Some(x + 1), Some(z)));
                let b = get(Some(x), z.checked_sub(1)).min(get(Some(x), Some(z + 1)));
                let step = slow(here) * CELL;
                let (near, far) = (a.min(b), a.max(b));
                if near == f32::MAX {
                    continue;
                }
                let next = if far - near >= step {
                    near + step
                } else {
                    (near + far + (2.0 * step * step - (far - near).powi(2)).sqrt()) / 2.0
                };
                time[here] = time[here].min(next);
            }
        }
    }
}

impl Surf {
    /// `height` is the ground's in the frame; `rock` whether rock stands out
    /// of the water; `hulls` the wrecks, from end to end.
    pub fn new(
        height: impl Fn(Vec2) -> f32,
        rock: impl Fn(Vec2) -> bool,
        hulls: &[(Vec2, Vec2)],
    ) -> Self {
        let (nx, nz) = SIZE;
        let count = nx * nz;
        let places = || (0..nz).flat_map(|z| (0..nx).map(move |x| (x, z)));
        let dry: Vec<f32> = places().map(|(x, z)| height(point(x, z))).collect();
        let solid: Vec<bool> = places()
            .map(|(x, z)| {
                let at = point(x, z);
                let hull = |&(a, b): &(Vec2, Vec2)| super::layout::from_line(at, a, b) < 3.2;
                dry[id(x, z)] > WATER_LEVEL || rock(at) || hulls.iter().any(hull)
            })
            .collect();

        // How far the nearest thing is that stands out.
        let mut away: Vec<f32> = (solid.iter())
            .map(|solid| if *solid { 0.0 } else { f32::MAX })
            .collect();
        sweep(&mut away, |_| 1.0, |i| solid[i]);

        // Waves come in from the sea a little aslant.
        let coming = Vec2::new(0.22, -1.0).normalize();
        let edge = |i: usize| {
            let (x, z) = (i % nx, i / nx);
            z == nz - 1 || ((x == 0 || x == nx - 1) && !solid[i])
        };
        let straight = |i: usize| {
            let from = LOW + Vec2::new(0.0, (nz - 1) as f32 * CELL);
            (point(i % nx, i / nx) - from).dot(coming) / SPEED.0
        };
        let mut late: Vec<f32> = (0..count)
            .map(|i| if edge(i) { straight(i) } else { f32::MAX })
            .collect();
        let slow = |i: usize| {
            if solid[i] {
                return 1.0 / THROUGH;
            }
            let deep = (WATER_LEVEL - dry[i]).max(0.0);
            1.0 / ((9.81 * deep).sqrt() * 0.62).clamp(SPEED.1, SPEED.0)
        };
        sweep(&mut late, slow, edge);
        // Never below 0, wherever the slant begins.
        let least = late.iter().copied().fold(f32::MAX, f32::min);
        late.iter_mut().for_each(|late| *late -= least);

        let mut cells = vec![Swell::default(); count];
        for (x, z) in places() {
            let i = id(x, z);
            let slope = |field: &[f32]| {
                let (x0, x1) = (x.saturating_sub(1), (x + 1).min(nx - 1));
                let (z0, z1) = (z.saturating_sub(1), (z + 1).min(nz - 1));
                Vec2::new(
                    (field[id(x1, z)] - field[id(x0, z)]) / ((x1 - x0) as f32 * CELL),
                    (field[id(x, z1)] - field[id(x, z0)]) / ((z1 - z0) as f32 * CELL),
                )
            };
            let way = slope(&late);
            let at = point(x, z);
            let deep = WATER_LEVEL - dry[i];
            // Calmer behind rocks, where the waves had to turn.
            let turned = way.normalize_or(coming).dot(coming);
            let open = 0.3 + 0.7 * smoothstep(-0.1, 0.75, turned);
            let shore = smoothstep(26.0, 4.0, away[i]);
            let end = LOW + Vec2::new((nx - 1) as f32, (nz - 1) as f32) * CELL;
            let inside = (at.x - LOW.x).min(end.x - at.x).min(end.y - at.y);
            let fade = smoothstep(0.0, FADE, inside);
            let high = HIGH * open * (1.0 + 0.75 * shore);
            // No higher than the water there can carry.
            let high = high.min(0.16 + 0.42 * deep.max(0.0)) * fade;
            let shallow = smoothstep(2.4, 0.8, deep);
            let breaking = smoothstep(13.0, 3.0, away[i]).max(shallow) * (0.3 + 0.7 * open) * fade;
            cells[i] = Swell {
                late: late[i],
                high,
                breaking,
                away: away[i].min(40.0),
                way,
            };
        }
        let mut surf = Self {
            cells,
            dry,
            strikes: Vec::new(),
        };
        surf.strikes = surf.struck(&solid, &away);
        surf
    }

    /// Where waves strike what stands out of the sea, the hardest first.
    fn struck(&self, solid: &[bool], away: &[f32]) -> Vec<Strike> {
        let (nx, nz) = SIZE;
        let mut all = Vec::new();
        for z in 1..nz - 1 {
            for x in 1..nx - 1 {
                let i = id(x, z);
                // The last wet place before the rock; a beach only laps.
                if solid[i] || away[i] > CELL * 1.2 || WATER_LEVEL - self.dry[i] < 0.9 {
                    continue;
                }
                let out = Vec2::new(away[i + 1] - away[i - 1], away[i + nx] - away[i - nx])
                    .normalize_or_zero();
                let swell = &self.cells[i];
                let square = swell.way.normalize_or_zero().dot(-out);
                let force = square.max(0.0) * (swell.high / (HIGH * 1.75));
                if force > 0.22 {
                    all.push(Strike {
                        at: point(x, z) - out * CELL * 0.4,
                        out,
                        late: swell.late,
                        force,
                    });
                }
            }
        }
        all.sort_by(|a, b| b.force.total_cmp(&a.force));
        let mut kept: Vec<Strike> = Vec::new();
        for strike in all {
            if (kept.iter()).all(|other| other.at.distance(strike.at) > STRIKES_APART) {
                kept.push(strike);
            }
        }
        kept
    }

    /// The waves at `at` in the frame, if they reach there.
    pub fn at(&self, at: Vec2) -> Option<Swell> {
        let g = (at - LOW) / CELL;
        let (nx, nz) = SIZE;
        if g.x < 0.0 || g.y < 0.0 || g.x >= (nx - 1) as f32 || g.y >= (nz - 1) as f32 {
            return None;
        }
        let (x, z) = (g.x as usize, g.y as usize);
        let f = g.fract();
        let mix = |pick: fn(&Swell) -> f32| {
            let c = |x, z| pick(&self.cells[id(x, z)]);
            lerp(
                lerp(c(x, z), c(x + 1, z), f.x),
                lerp(c(x, z + 1), c(x + 1, z + 1), f.x),
                f.y,
            )
        };
        Some(Swell {
            late: mix(|s| s.late),
            high: mix(|s| s.high),
            breaking: mix(|s| s.breaking),
            away: mix(|s| s.away),
            way: Vec2::new(mix(|s| s.way.x), mix(|s| s.way.y)),
        })
    }

    /// How far the waves lift the sea at `at` at time `now`; the twin of
    /// `surf_lift` in `sea.wesl`.
    pub fn lift(&self, at: Vec2, now: f32) -> f32 {
        let Some(swell) = self.at(at) else {
            return 0.0;
        };
        let turns = (now - swell.late) / PERIOD;
        let turn = (turns - turns.floor()).powf(lerp(1.0, 0.8, swell.breaking));
        let bump = (turn * std::f32::consts::PI)
            .sin()
            .powi(2)
            .powf(lerp(1.2, 2.6, swell.breaking));
        swell.high * (2.0 * size(turns.floor()) * bump - 0.6)
    }

    /// The middle of the sea the waves run over and half its size, in the
    /// frame.
    pub fn bounds() -> (Vec2, Vec2) {
        let size = Vec2::new((SIZE.0 - 1) as f32, (SIZE.1 - 1) as f32) * CELL;
        (LOW + size / 2.0, size / 2.0)
    }

    /// The surface in tiles, without what lies well under dry land.
    pub fn water(&self) -> Vec<Water> {
        let (nx, nz) = (SIZE.0 - 1, SIZE.1 - 1);
        let wet = |x: usize, z: usize| self.dry[id(x, z)] < WATER_LEVEL + 2.2;
        let mut tiles = Vec::new();
        for z0 in (0..nz).step_by(TILE) {
            for x0 in (0..nx).step_by(TILE) {
                let (x1, z1) = ((x0 + TILE).min(nx), (z0 + TILE).min(nz));
                let wide = x1 - x0 + 1;
                let mut points = Vec::with_capacity(wide * (z1 - z0 + 1));
                for z in z0..=z1 {
                    for x in x0..=x1 {
                        points.push((point(x, z), self.cells[id(x, z)]));
                    }
                }
                let mut indices = Vec::new();
                for z in z0..z1 {
                    for x in x0..x1 {
                        if !(wet(x, z) || wet(x + 1, z) || wet(x, z + 1) || wet(x + 1, z + 1)) {
                            continue;
                        }
                        let a = ((z - z0) * wide + x - x0) as u32;
                        let (b, c) = (a + 1, a + wide as u32);
                        // Anticlockwise from above, as rock is.
                        indices.extend([a, c, b, b, c, c + 1]);
                    }
                }
                if !indices.is_empty() {
                    tiles.push(Water { points, indices });
                }
            }
        }
        tiles
    }
}
