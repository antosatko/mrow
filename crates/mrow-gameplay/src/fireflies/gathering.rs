//! The gathering: some nights, in Adventure, fireflies from all around draw
//! together over one spot in a swamp and hang there until dawn. Which swamps
//! and where is set by the world's seed and the night, so it is there before
//! the player comes and stays when they turn back. `Gathering` tells the rest
//! of the game where it is.

use std::f32::consts::TAU;

use bevy::{
    platform::collections::HashMap,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use super::{Fly, Swarm};
use crate::{
    terrain::{Biome, MUD, SplitMix, Terrain, TerrainFocus, TerrainHeight, smoothstep},
    weather::Weather,
};

/// Side of the squares of land that may hold one a night, and the share of
/// those with a fitting spot that do.
const REGION: f32 = 1024.0;
const CHANCE: f32 = 0.45;
/// How near the car a gathering must be to be there at all, and how far it
/// may be left behind, in metres.
const NOTICED: f32 = 550.0;
const LEFT: f32 = 700.0;
/// How dark it is, as `Day::night`, when they start to draw together and
/// when all have come.
const DARK: (f32, f32) = (0.75, 1.0);
/// Seconds they take when that is sudden.
const DRAWING: f32 = 25.0;
/// Fireflies in the swarm, in the thin plume that rises from it over banks
/// and bushes, up to `TOP` metres, and on their way to it.
const SWARM: usize = 260;
const PLUME: usize = 55;
const TOP: f32 = 19.0;
const STRAYS: usize = 70;
/// Share of them that are green.
const GREEN: f32 = 0.25;
/// How far off the strays set out, in metres.
const FROM: (f32, f32) = (18.0, 75.0);
/// Points tried for a spot in a region, and near the car when asked for one.
const TRIES: usize = 2000;
/// How near the car and how far a gathering that is asked for may be.
const CALLED: (f32, f32) = (45.0, 200.0);
/// Fitting spots compared, and how far from a road one is still seen.
const COMPARED: usize = 48;
const VIEW: f32 = 210.0;

/// Where fireflies gather tonight.
#[derive(Resource, Default)]
pub struct Gathering {
    swarm: Option<Swarm>,
    /// How far they have drawn together, 0 to 1.
    drawn: f32,
    /// Asked for by day: it waits for the night.
    waiting: bool,
    /// Something holds them there just now, day or night (`keep`).
    kept: bool,
    /// A spot nothing draws them to any more, and the night that ended.
    shunned: Option<(Vec3, u32)>,
    /// The spots of tonight's regions near the car, once found.
    regions: HashMap<IVec2, Region>,
    night: u32,
}

enum Region {
    Sought(Task<Option<Vec3>>),
    Found(Option<Vec3>),
}

impl Gathering {
    /// The mud the swarm hangs over, from when the first fireflies come until
    /// the last have left. A car can drive there, and the land is open and
    /// nearly flat for `ROOM` metres around.
    pub fn spot(&self) -> Option<Vec3> {
        let swarm = self.swarm.as_ref()?;
        (self.drawn > 0.0).then_some(swarm.anchor)
    }

    /// How far they have drawn together, 0 to 1.
    pub fn drawn(&self) -> f32 {
        self.drawn
    }

    /// Has them gather near `from` tonight, or once it is dark, and gives the
    /// spot; `None` if there is none that fits. Replaces any other gathering.
    pub(crate) fn call(&mut self, terrain: &Terrain, from: Vec2) -> Option<Vec3> {
        let mut rng = SplitMix::new(terrain.seed ^ 0xCA11, from.as_ivec2());
        let spot = seek(&terrain.height, &mut rng, |rng| {
            let out = CALLED.0 + (CALLED.1 - CALLED.0) * rng.unit();
            from + Vec2::from_angle(rng.unit() * TAU) * out
        })?;
        self.swarm = Some(swarm(&terrain.height, spot));
        self.drawn = 0.0;
        self.waiting = true;
        Some(spot)
    }

    /// Has them stay over `spot`, also by day. Lasts only while it is asked
    /// for every frame.
    pub(crate) fn keep(&mut self, terrain: &Terrain, spot: Vec3) {
        self.kept = true;
        if (self.swarm.as_ref()).is_none_or(|swarm| swarm.anchor.distance(spot) > 1.0) {
            self.swarm = Some(swarm(&terrain.height, spot));
            self.drawn = 1.0;
        }
    }

    /// Scatters those over `spot`, and has none gather there again (`shun`).
    pub(crate) fn release(&mut self, spot: Vec3, tonight: u32) {
        self.shun(spot, tonight);
        if let Some(swarm) = &mut self.swarm
            && swarm.anchor.distance(spot) <= 1.0
        {
            swarm.part(self.drawn);
        }
    }

    /// Has none gather over `spot` on this drive unless they are called, nor
    /// on `night` anywhere near it, where they would show up all at once.
    pub(crate) fn shun(&mut self, spot: Vec3, night: u32) {
        self.shunned = Some((spot, night));
    }

    /// Whether they keep away from `spot` tonight.
    fn shuns(&self, spot: Vec3) -> bool {
        self.shunned.is_some_and(|(shunned, night)| {
            let near = if night == self.night { LEFT } else { 1.0 };
            shunned.distance(spot) < near
        })
    }

    pub(super) fn swarm(&mut self) -> Option<&mut Swarm> {
        self.swarm.as_mut()
    }
}

pub(super) fn reset(mut gathering: ResMut<Gathering>) {
    *gathering = Gathering::default();
}

/// Finds tonight's gathering near the car, and draws it together or lets it
/// go as night falls and ends.
pub(super) fn gather(
    time: Res<Time>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    weather: Res<Weather>,
    gathering: ResMut<Gathering>,
) {
    let dark = smoothstep(DARK.0, DARK.1, weather.day().night);
    let car = focus.0.xz();
    let gathering = gathering.into_inner();
    let kept = std::mem::take(&mut gathering.kept);
    let dark = if kept { 1.0 } else { dark };
    if let Some(parting) = (gathering.swarm.as_ref()).and_then(|swarm| swarm.parting.as_ref()) {
        gathering.drawn = parting.drawn();
        if gathering.drawn <= 0.0 {
            gathering.swarm = None;
        }
        return;
    }
    if let Some(swarm) = &gathering.swarm {
        let step = time.delta_secs() / DRAWING;
        gathering.drawn += (dark - gathering.drawn).clamp(-step, step);
        gathering.waiting &= dark <= 0.0;
        let over = dark <= 0.0 && gathering.drawn <= 0.0 && !gathering.waiting;
        if over || swarm.anchor.xz().distance(car) > LEFT {
            gathering.drawn = 0.0;
            gathering.swarm = None;
        }
        return;
    }
    if dark <= 0.0 {
        return;
    }
    if gathering.night != weather.tonight() {
        gathering.night = weather.tonight();
        gathering.regions.clear();
    }
    let low = ((car - NOTICED) / REGION).floor().as_ivec2();
    let high = ((car + NOTICED) / REGION).floor().as_ivec2();
    for x in low.x..=high.x {
        for z in low.y..=high.y {
            let region = IVec2::new(x, z);
            let night = gathering.night;
            let known = (gathering.regions.entry(region)).or_insert_with(|| {
                let (height, seed) = (terrain.height.clone(), terrain.seed);
                Region::Sought(
                    AsyncComputeTaskPool::get()
                        .spawn(async move { tonight(&height, seed, region, night) }),
                )
            });
            if let Region::Sought(task) = known
                && let Some(spot) = block_on(poll_once(task))
            {
                *known = Region::Found(spot);
            }
            if let Region::Found(Some(spot)) = *known
                && spot.xz().distance(car) < NOTICED
                && !gathering.shuns(spot)
            {
                gathering.swarm = Some(swarm(&terrain.height, spot));
                // They came before the player did.
                gathering.drawn = dark;
                return;
            }
        }
    }
}

/// Where fireflies gather in `region` on `night`, if they do.
fn tonight(height: &TerrainHeight, seed: u32, region: IVec2, night: u32) -> Option<Vec3> {
    let mut rng = SplitMix::new(seed ^ 0x6A7B_E21D ^ night.wrapping_mul(0x9E37_79B9), region);
    if rng.unit() >= CHANCE {
        return None;
    }
    seek(height, &mut rng, |rng| {
        (region.as_vec2() + Vec2::new(rng.unit(), rng.unit())) * REGION
    })
}

/// The best of the first fitting spots `pick` comes upon: the one nearest a
/// road from which it is seen.
fn seek(
    height: &TerrainHeight,
    rng: &mut SplitMix,
    mut pick: impl FnMut(&mut SplitMix) -> Vec2,
) -> Option<Vec3> {
    (0..TRIES)
        .map(|_| pick(rng))
        .filter_map(|at| fitting(height, at))
        .take(COMPARED)
        .min_by(|a, b| from_road(height, *a).total_cmp(&from_road(height, *b)))
}

/// How far around a spot the land must be open and nearly flat.
const ROOM: f32 = 32.0;

/// The ground at `at` if fireflies may gather there: wet mud at the edge
/// of a marsh pool or on a bank in it, off the road, with room around it for a car
/// to come and go.
fn fitting(height: &TerrainHeight, at: Vec2) -> Option<Vec3> {
    // The cheapest tests first.
    if height.biomes.weights(at.x, at.y)[Biome::SWAMP] < 0.6 {
        return None;
    }
    let water = height.water(at);
    if !water.marsh || water.outside > 4.0 || height.on_road(at) {
        return None;
    }
    let ground = height.height(at.x, at.y);
    if !(-0.12..0.35).contains(&(ground - water.surface)) || height.ground_kinds(at)[MUD] < 0.5 {
        return None;
    }
    let around = |out: f32, rise: f32| {
        (0..8).all(|step| {
            let point = at + Vec2::from_angle(step as f32 / 8.0 * TAU) * out;
            let water = height.water(point);
            // Pools are shallow; rivers and lakes are not.
            (water.marsh || water.outside > 3.0)
                && (height.height(point.x, point.y) - ground).abs() < rise
                && !height.on_site(point, 4.0)
        })
    };
    (around(3.5, 0.7) && around(ROOM * 0.5, 2.0) && around(ROOM, 3.0))
        .then(|| Vec3::new(at.x, ground, at.y))
}

/// About how far `spot` is from a road with a clear view of the swarm over it,
/// looking no farther than `VIEW`; more than that if there is none.
fn from_road(height: &TerrainHeight, spot: Vec3) -> f32 {
    // The lower part of the plume.
    let swarm = spot + Vec3::Y * 9.0;
    let sees = |eye: Vec3| {
        (1..8).all(|step| {
            let point = eye.lerp(swarm, step as f32 / 8.0);
            height.height(point.x, point.z) < point.y
        })
    };
    (1..=(VIEW / 30.0) as i32)
        .map(|ring| ring as f32 * 30.0)
        .find(|out| {
            (0..16).any(|step| {
                let point = spot.xz() + Vec2::from_angle(step as f32 / 16.0 * TAU) * *out;
                (height.road(point))
                    .filter(|road| road.distance < 15.0)
                    .is_some_and(|road| sees(point.extend(road.height + 2.0).xzy()))
            })
        })
        .unwrap_or(f32::MAX)
}

/// The swarm over `spot`, and the strays on their way to it.
fn swarm(height: &TerrainHeight, spot: Vec3) -> Swarm {
    let mut rng = SplitMix::new(0x5A4D, spot.xz().as_ivec2());
    let surface = height.water(spot.xz()).surface.max(spot.y) - spot.y;
    let mut flies = Vec::with_capacity(SWARM + PLUME + STRAYS);
    for _ in 0..SWARM {
        // A ball, thickest in the middle, that sags toward the mud.
        let up = 0.7 + 8.5 * rng.unit().powf(1.5);
        let wide = (1.0 - ((up - 3.2) / 7.0).powi(2)).max(0.1).sqrt();
        let out = 7.0 * wide * rng.unit().powf(0.7);
        let around = Vec2::from_angle(rng.unit() * TAU) * out;
        let mut fly = Fly::new(
            Vec3::new(around.x, surface + up, around.y),
            surface + 0.25,
            GREEN,
            &mut rng,
        );
        fly.turn = (0.05 + 0.16 * rng.unit()) * if rng.unit() < 0.8 { 1.0 } else { -1.0 };
        // Nearly in step: their flashes run through the swarm as waves.
        fly.period = 3.2;
        fly.phase = (out * 0.07 + up * 0.05 + 0.38 * rng.unit()).fract();
        flies.push(fly);
    }
    for _ in 0..PLUME {
        let up = 7.0 + (TOP - 7.0) * rng.unit().powf(1.4);
        let around = Vec2::from_angle(rng.unit() * TAU) * (0.5 + 2.2 * rng.unit());
        let home = Vec3::new(around.x, surface + up, around.y);
        let mut fly = Fly::new(home, surface + 0.25, GREEN, &mut rng);
        fly.turn = 0.15 + 0.2 * rng.unit();
        fly.period = 3.2;
        fly.phase = (up * 0.05 + 0.38 * rng.unit()).fract();
        flies.push(fly);
    }
    for _ in 0..STRAYS {
        let out = FROM.0 + (FROM.1 - FROM.0) * rng.unit();
        let at = spot.xz() + Vec2::from_angle(rng.unit() * TAU) * out;
        let ground = height.height(at.x, at.y).max(height.water_surface(at));
        let home = Vec3::new(at.x, ground + 0.8 + 1.8 * rng.unit(), at.y) - spot;
        let mut fly = Fly::new(home, surface + 0.25, GREEN, &mut rng);
        // About 1.3 m/s.
        fly.drawn = 1.3 / out;
        flies.push(fly);
    }
    Swarm {
        surface: height.water(spot.xz()).surface,
        anchor: spot,
        flies,
        closing: true,
        parting: None,
    }
}
