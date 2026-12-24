//! What the Reefs are laid out as, in their frame: the earth pier from the
//! cove out to the harpoon gun, the lighthouse and the buildings round it on
//! the headland, the road (`road.rs`), fences and lamps, and where the wrecks
//! lie. Also how the pier raises the land of `ground.rs`. The rocks are
//! `rocks.rs`.

use bevy::prelude::*;

use super::{
    WATER_LEVEL,
    ground::{Ground, LAND, PAD},
    road::Road,
    smoothstep,
};
use crate::terrain::{Fixture, SplitMix};

/// The pier's top over the water, the half width of its top, and the radius
/// of the round head the gun stands on.
const PIER_TOP: f32 = 2.4;
const PIER_HALF: f32 = 3.6;
const PIER_HEAD: f32 = 8.0;
/// Grade of its flanks, down to the sea floor.
const PIER_FLANK: f32 = 1.05;
/// Straight pieces the road's bend is given by.
const BENDS: usize = 40;
/// How far inland the road comes from, where the Reefs begin to be the land.
const INLAND: f32 = 208.0;
/// How far apart the ends of the loop at its start pull it, in metres.
const TURN: f32 = 42.0;
/// How far short of the gun it ends.
const SHORT: f32 = 9.0;
/// Half the sides of the fenced yard round the lighthouse, along the shore,
/// and how far it reaches inland and to the sea.
const YARD: (f32, f32, f32) = (20.0, 21.0, 10.0);
/// How far to the sea of the lighthouse the wall on the brow is, about.
const BROW_WALL: f32 = 19.0;
/// Half the gap in its fence that the road passes through.
const GATE: f32 = 4.6;
/// Metres between the lanterns along the road and on the pier.
const LANTERNS: f32 = 34.0;
const PIER_LANTERNS: f32 = 21.0;
/// The green pickup among the models of parked cars.
const PICKUP: u32 = 2;

/// The earth pier: from `root` on the beach along `way`.
pub(crate) struct Pier {
    pub root: Vec2,
    pub way: Vec2,
    pub length: f32,
    pub top: f32,
}

impl Pier {
    pub fn end(&self) -> Vec2 {
        self.root + self.way * self.length
    }

    /// How far `p` is from the pier's top edge, outward, and how far along
    /// it `p` is.
    fn off(&self, p: Vec2) -> (f32, f32) {
        let along = (p - self.root).dot(self.way);
        let across = (p - self.root).perp_dot(self.way).abs();
        if along >= self.length {
            ((p - self.end()).length() - PIER_HEAD, along)
        } else {
            let head = (p - self.end()).length() - PIER_HEAD;
            ((across - PIER_HALF).min(head), along)
        }
    }

    /// How much `p` is on its flanks of dumped rock, 0 to 1.
    pub fn flank(&self, p: Vec2) -> f32 {
        let (off, along) = self.off(p);
        smoothstep(-0.5, 0.4, off) * smoothstep(9.0, 6.0, off) * smoothstep(-9.0, -3.0, along)
    }

    /// Whether `p` is on the pier, with `margin` to spare.
    pub fn takes(&self, p: Vec2, margin: f32) -> bool {
        let (off, along) = self.off(p);
        off < margin && along > -margin
    }
}

/// A wreck that lies off the coast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wreck {
    Monitor,
    Omd,
}

impl Wreck {
    /// Half its length, about.
    pub fn half(self) -> f32 {
        match self {
            Self::Omd => 10.0,
            _ => 24.0,
        }
    }
}

/// A fixture on the Reefs: where, its model's +X way, and which variant.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stand {
    pub fixture: Fixture,
    pub at: Vec2,
    pub way: Vec2,
    pub variant: u32,
}

pub(super) struct Layout {
    pub pier: Pier,
    /// Where the lighthouse stands, and the way its door looks.
    pub lighthouse: (Vec2, Vec2),
    pub stands: Vec<Stand>,
    pub road: Road,
    /// The fences, each from post to post.
    pub fences: Vec<Vec<Vec2>>,
    /// Each wreck, where it lies, and the way its bow points.
    pub wrecks: Vec<(Wreck, Vec2, Vec2)>,
}

/// A model's +X way that turns its front (+Z) to `front`.
fn facing(front: Vec2) -> Vec2 {
    Vec2::new(front.y, -front.x)
}

/// How far `p` is from the segment from `a` to `b`.
pub(super) fn from_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl Layout {
    pub fn new(seed: u32, ground: &Ground) -> Self {
        let mut rng = SplitMix::new(seed, IVec2::new(-3, 5));
        // The pier leaves the beach at the cove's middle, leaning away from
        // the headland.
        let lean = (ground.cove - ground.head).signum() * (0.1 + rng.unit() * 0.25);
        let way = Vec2::new(lean.sin(), lean.cos());
        let shore = ground.coast(ground.cove);
        let root = Vec2::new(ground.cove, shore - 6.0);
        let pier = Pier {
            root,
            way,
            length: 6.0 + 60.0 + rng.unit() * 35.0,
            top: WATER_LEVEL + PIER_TOP,
        };
        let end = pier.end();

        let light = ground.light;
        let to_cove = Vec2::new(ground.cove - ground.head, 0.0).normalize();
        let door = (to_cove - Vec2::Y * 0.4).normalize();

        // The wrecks lie a short way out, in line with the gun, broadside to it.
        let mut wrecks = Vec::new();
        for (wreck, reach, turn) in [
            (
                Wreck::Monitor,
                190.0 + rng.unit() * 45.0,
                0.18 + rng.unit() * 0.14,
            ),
            (
                Wreck::Omd,
                120.0 + rng.unit() * 35.0,
                -0.2 - rng.unit() * 0.16,
            ),
        ] {
            let at = end + Vec2::from_angle(turn).rotate(way) * reach;
            let back = (light - at).normalize();
            let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let bow = Vec2::from_angle(side * (1.35 + rng.unit() * 0.4)).rotate(back);
            wrecks.push((wreck, at, bow));
        }
        // Another gunboat, out to the side away from the headland. It draws
        // on numbers of its own, so that nothing else moves for it.
        let mut own = SplitMix::new(seed, IVec2::new(-3, 6));
        let side = -(ground.cove - ground.head).signum();
        let turn = side * (0.62 + own.unit() * 0.1);
        let at = end + Vec2::from_angle(turn).rotate(way) * (140.0 + own.unit() * 25.0);
        let bow = Vec2::from_angle(side * 1.7).rotate((end - at).normalize());
        wrecks.push((Wreck::Omd, at, bow));

        let mut stands = stands(ground, light, door, rng.next() as u32);
        // One road bends from the door inland, round the cove's steep side,
        // and down its beach to the pier.
        let from = light + door * 5.0;
        let bends = [
            from,
            Vec2::new(light.x.lerp(ground.cove, 0.2), shore - 95.0),
            Vec2::new(ground.cove, shore - 150.0),
            root,
        ];
        let on_path = |i: usize| {
            let t = i as f32 / BENDS as f32;
            let [a, b, c] = [0, 1, 2].map(|k| bends[k].lerp(bends[k + 1], t));
            a.lerp(b, t).lerp(b.lerp(c, t), t)
        };
        let mut main: Vec<_> = (0..=BENDS).map(on_path).collect();
        let to_pier: f32 = main.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        main.push(end - way * SHORT);
        // Another comes from inland and joins it where it turns.
        let joint = main[BENDS * 2 / 5];
        let from = Vec2::new(joint.x + 14.0 * to_cove.x, TURN * 0.75 - INLAND);
        let bend = joint.lerp(from, 0.5) + Vec2::X * 5.0 * to_cove.x;
        let inland = (0..=12).map(|i| {
            let t = i as f32 / 12.0;
            from.lerp(bend, t).lerp(bend.lerp(joint, t), t)
        });
        // Where it comes in, lorries turn round in a loop.
        let back = (from - bend).normalize() * TURN;
        let turn = (0..16).map(|i| {
            let t = i as f32 / 16.0;
            let wide = back.perp() * 0.85;
            from + (back + wide) * (3.0 * (1.0 - t).powi(2) * t)
                + (back - wide) * (3.0 * (1.0 - t) * t * t)
        });
        let inland = turn.chain(inland);
        let parking = light + door * 14.0;
        let (fences, posts) = yard(&main, light);
        stands.extend(posts);
        stands.extend(lit(&main, to_pier, light, door));
        stands.extend(keepers(parking, light, door));
        let lines = [(main.clone(), to_pier), (inland.collect(), f32::MAX)];
        let mut layout = Self {
            pier,
            lighthouse: (light, door),
            stands,
            road: Road::default(),
            fences,
            wrecks,
        };
        layout.road = Road::new(&lines, |at| ground.at(at, LAND, &layout));
        layout
    }

    /// `height` at `p` with the pier built in.
    pub fn raise(&self, p: Vec2, height: f32, ground: &Ground) -> f32 {
        let mut height = height;
        // The pier: a flat top, rough flanks of dumped rock.
        let (off, along) = self.pier.off(p);
        if along > -12.0 && off < 20.0 {
            let rough = 0.9 * ground.n(p, 1.7, 9.0) * smoothstep(0.3, 1.5, off);
            let crown = 0.12 * (1.0 - (off / PIER_HALF + 1.0).clamp(0.0, 1.0));
            let top = self.pier.top + crown - off.max(0.0) * PIER_FLANK + rough;
            // It runs up out of the beach.
            let top = top - (-along).max(0.0) * 0.25;
            height = height.max(top);
        }
        self.road.carve(p, height)
    }

    /// How worn the ground is at `p`, 0 to 1, on the pier and elsewhere.
    pub fn trodden(&self, p: Vec2, ground: &Ground) -> (f32, f32) {
        let (off, along) = self.pier.off(p);
        let pier = if along > -4.0 {
            smoothstep(0.5, -0.8, off)
        } else {
            0.0
        };
        let wobble = 0.8 * ground.n(p, 4.0, 10.0);
        // The whole of the fenced yard, out to the wall on the brow.
        let (half, inland, _) = YARD;
        let q = p - self.lighthouse.0;
        let inside = (half - q.x.abs()).min(q.y + inland).min(BROW_WALL - q.y);
        let yard = smoothstep(-1.2, 0.6, inside + wobble);
        (pier, yard)
    }

    /// Whether trees and rocks may stand at `p`.
    pub fn open(&self, p: Vec2) -> bool {
        p.distance(self.lighthouse.0) > PAD.1
            && !self.pier.takes(p, 4.0)
            && self.road.off(p, 6.5) > 6.0
            && (self.stands.iter()).all(|stand| stand.at.distance(p) > 5.0)
    }
}

/// The point of `line` where it first is `away` metres along, and its way.
fn along(line: &[Vec2], mut away: f32) -> Option<(Vec2, Vec2)> {
    line.windows(2).find_map(|pair| {
        let length = pair[0].distance(pair[1]);
        away -= length;
        (away < 0.0 && length > 0.0).then(|| {
            let way = (pair[1] - pair[0]) / length;
            (pair[1] + way * away, way)
        })
    })
}

/// The fence round the lighthouse's yard, open to the sea, and the stone
/// posts where the road goes through it; and one beside the road, on the side
/// of the cliff, where it runs down to the cove.
fn yard(road: &[Vec2], light: Vec2) -> (Vec<Vec<Vec2>>, Vec<Stand>) {
    let (half, inland, seaward) = YARD;
    let back = light.y - inland;
    let gate = (road.windows(2))
        .find(|pair| pair[0].y >= back && pair[1].y < back)
        .map_or(light.x, |pair| pair[0].midpoint(pair[1]).x)
        .clamp(light.x - half + GATE, light.x + half - GATE);
    let corner = |x: f32, y: f32| Vec2::new(light.x + x, y);
    let mut fences: Vec<_> = [-1.0, 1.0]
        .map(|side| {
            vec![
                corner(half * side, light.y + seaward),
                corner(half * side, back),
                Vec2::new(gate + GATE * side, back),
            ]
        })
        .into();
    let count = road.len();
    let beside = (count * 5 / 9..count * 5 / 6).filter_map(|i| {
        let way = (road.get(i + 1)? - road[i]).normalize_or_zero();
        let out = way.perp();
        let side = if (light - road[i]).dot(out) > 0.0 {
            1.0
        } else {
            -1.0
        };
        Some(road[i] + out * side * 5.2)
    });
    fences.push(beside.step_by(3).collect());
    let posts = [-1.0, 1.0].map(|side| Stand {
        fixture: Fixture::GatePost,
        at: Vec2::new(gate + (GATE - 0.2) * side, back),
        way: Vec2::X,
        variant: 0,
    });
    (fences, posts.into())
}

/// Lanterns along the road, by turns on its left and right, on the pier, and
/// by the parking.
fn lit(road: &[Vec2], to_pier: f32, light: Vec2, door: Vec2) -> Vec<Stand> {
    let lantern = |at: Vec2, way: Vec2| Stand {
        fixture: Fixture::SeaLantern,
        at,
        way,
        variant: 0,
    };
    let mut stands = Vec::new();
    let count = (to_pier / LANTERNS) as usize;
    for i in 1..count {
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        if let Some((at, way)) = along(road, i as f32 * LANTERNS) {
            stands.push(lantern(at + way.perp() * side * 4.3, -way.perp() * side));
        }
    }
    let mut away = to_pier + 12.0;
    while let Some((at, way)) = along(road, away) {
        stands.push(lantern(at + way.perp() * 3.25, -way.perp()));
        away += PIER_LANTERNS;
    }
    let side = door.perp();
    for side in [side, -side] {
        stands.push(lantern(light + door * 16.0 + side * 5.0, -side));
    }
    stands
}

/// The keeper's pickup where it is parked, and what they left about it.
fn keepers(parking: Vec2, light: Vec2, door: Vec2) -> Vec<Stand> {
    let side = door.perp();
    let stand = |fixture, at, way, variant| Stand {
        fixture,
        at,
        way,
        variant,
    };
    vec![
        stand(
            Fixture::ParkedCar,
            parking,
            facing(side + door * 0.12).normalize(),
            PICKUP,
        ),
        stand(Fixture::Barrel, light + side * 6.2 + door * 1.0, Vec2::X, 0),
        stand(Fixture::Barrel, light + side * 6.9 + door * 1.6, Vec2::Y, 0),
        stand(Fixture::Crate, light + side * 6.0 + door * 2.6, door, 1),
        stand(
            Fixture::TownBench,
            light - side * 4.6 + door * 3.6,
            facing(door),
            0,
        ),
    ]
}

/// The buildings round the lighthouse, the wall along the brow before it,
/// and a buoy laid up on the beach.
fn stands(ground: &Ground, light: Vec2, door: Vec2, seed: u32) -> Vec<Stand> {
    let buoy = ground.cove + (ground.head - ground.cove).signum() * 12.0;
    let inland = Vec2::NEG_Y;
    // Behind the lighthouse, off the road that comes to its door.
    let store = inland * 13.0 - Vec2::X * door.x.signum() * 9.0;
    let mut stands = vec![
        Stand {
            fixture: Fixture::OilStore,
            at: light + store,
            way: facing(-store.normalize()),
            variant: seed,
        },
        Stand {
            fixture: Fixture::SignalMast,
            at: light - Vec2::X * door.x.signum() * 13.0 - inland,
            way: Vec2::X,
            variant: seed,
        },
        Stand {
            fixture: Fixture::OldBuoy,
            at: Vec2::new(buoy, ground.coast(buoy) - 6.0),
            way: Vec2::from_angle(0.7),
            variant: seed,
        },
    ];
    // The fog horn on the brow before the lighthouse, mouth to the sea.
    let x = ground.head + 9.0;
    stands.push(Stand {
        fixture: Fixture::FogHorn,
        at: Vec2::new(x, ground.coast(x) - 9.5),
        way: facing(Vec2::Y),
        variant: seed,
    });
    // A low wall along the brow, either side of the horn.
    for i in -5..=4 {
        let x = ground.head + i as f32 * 4.1;
        if (x - (ground.head + 9.0)).abs() < 3.5 {
            continue;
        }
        let brow = ground.coast(x) - 7.0;
        let ahead = ground.coast(x + 1.0) - ground.coast(x - 1.0);
        stands.push(Stand {
            fixture: Fixture::SeaWall,
            at: Vec2::new(x, brow),
            way: Vec2::new(2.0, ahead).normalize(),
            variant: seed,
        });
    }
    stands
}
