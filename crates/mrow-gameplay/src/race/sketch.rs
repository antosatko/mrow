//! The map of a race for its screen: the whole course over the land, drawn
//! before the race is started. Those of the premade races ship with the game
//! (`examples/race_maps.rs` draws them); others are worked out on the task
//! pool while the screen is open.

use std::sync::Arc;

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

use super::{
    Challenge, Course, CustomRace, NoCourse, Planning, RaceEntry, RaceFacts, RaceKind,
    course::{self, START_LINE},
    map, race_seed,
};
use crate::{
    assets::asset_exists,
    terrain::{TerrainHeight, lies_on},
};

/// Pixels along each side of a sketch.
pub const SIDE: u32 = 640;
/// Land shown beyond the course, as a share of its size, and at least this
/// many metres.
const MARGIN: f32 = 0.12;
const LEAST_MARGIN: f32 = 120.0;
/// The same about the fields of a race that goes all over them, and how far
/// apart the dots are that mark those with things on them.
const FIELDS_MARGIN: f32 = 300.0;
const DOTS: f32 = 26.0;
/// Seconds a choice stands before its map is worked out, so that going
/// through the options does not start one for each.
const SETTLE: f32 = 0.5;

const ROUTE: Vec3 = Vec3::new(0.96, 0.93, 0.86);
const DARK: Vec3 = Vec3::new(0.05, 0.04, 0.035);
const GATE: Vec3 = Vec3::new(1.0, 0.5, 0.08);
const SPECTRE: Vec3 = Vec3::new(0.35, 0.85, 1.0);
const START: Vec3 = Vec3::new(0.35, 0.8, 0.35);

struct Drawn {
    challenge: Challenge,
    course: Option<Arc<Course>>,
    facts: RaceFacts,
    pixels: Vec<u8>,
}

/// How many more worlds may be tried for the player's own race when the one it
/// is set in has no course for it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeekWorld(pub u8);

impl SeekWorld {
    pub const MOST: Self = Self(40);
}

/// The map of the race that is chosen.
#[derive(Resource, Default)]
pub struct RaceSketch {
    pub image: Option<Handle<Image>>,
    /// What its course settles, once that is known.
    pub facts: Option<RaceFacts>,
    /// Whether it is still being worked out.
    pub drawing: bool,
    of: Option<Challenge>,
    settled: f32,
    task: Option<Task<Drawn>>,
}

/// Where the shipped map of a premade race is, among the assets.
pub fn shipped(challenge: &Challenge) -> String {
    format!("ui/races/{}.png", challenge.id)
}

/// The map of a race, `SIDE` pixels square, and its facts; none if the
/// world has no course for it.
pub fn sketch(challenge: &Challenge) -> Option<(Vec<u8>, RaceFacts)> {
    let drawn = draw(*challenge);
    drawn
        .course
        .is_some()
        .then_some((drawn.pixels, drawn.facts))
}

fn draw(challenge: Challenge) -> Drawn {
    let height = TerrainHeight::new(challenge.world());
    let course = course::plan(&height, &challenge, &|_| ()).map(Arc::new);
    let facts = (course.clone())
        .map(|course| RaceFacts::new(&challenge, course))
        .unwrap_or_default();
    let pixels =
        (course.as_ref()).map_or_else(Vec::new, |course| paint(&height, course, challenge.kind));
    Drawn {
        challenge,
        course,
        facts,
        pixels,
    }
}

/// Keeps the sketch that of the race chosen.
pub(super) fn follow_choice(
    time: Res<Time>,
    mut entry: ResMut<RaceEntry>,
    server: Res<AssetServer>,
    mut sketch: ResMut<RaceSketch>,
    mut planning: ResMut<Planning>,
    mut no_course: ResMut<NoCourse>,
    mut seek: ResMut<SeekWorld>,
    mut custom: ResMut<CustomRace>,
    mut images: ResMut<Assets<Image>>,
) {
    let chosen = entry.0;
    if sketch.of != Some(chosen) {
        let path = shipped(&chosen);
        let ready = !chosen.is_custom() && asset_exists(&path);
        sketch.image = ready.then(|| server.load(path));
        sketch.facts = (ready.then(|| RaceFacts::shipped(&chosen))).flatten();
        sketch.drawing = !ready;
        sketch.of = Some(chosen);
        sketch.settled = 0.0;
    }
    // One at a time: a map no longer wanted is still finished first.
    let done =
        (sketch.bypass_change_detection().task.as_mut()).and_then(|task| block_on(poll_once(task)));
    if let Some(drawn) = done {
        sketch.task = None;
        if drawn.challenge != chosen {
            return;
        }
        sketch.drawing = false;
        if let Some(course) = drawn.course {
            planning.know(chosen, course);
            sketch.facts = Some(drawn.facts);
            sketch.image = Some(images.add(picture(drawn.pixels, RenderAssetUsages::RENDER_WORLD)));
        } else if chosen.is_custom() && seek.0 > 0 {
            // On to the next world, and at once.
            seek.0 -= 1;
            custom.0.seed = race_seed();
            entry.0 = custom.0;
            sketch.of = Some(entry.0);
            sketch.drawing = true;
            sketch.settled = SETTLE;
        } else {
            no_course.0 = true;
        }
        return;
    }
    if !sketch.drawing || sketch.task.is_some() {
        return;
    }
    let sketch = sketch.bypass_change_detection();
    sketch.settled += time.delta_secs();
    if sketch.settled > SETTLE {
        sketch.task = Some(AsyncComputeTaskPool::get().spawn(async move { draw(chosen) }));
    }
}

/// `pixels` of a sketch as an image.
pub fn picture(pixels: Vec<u8>, usage: RenderAssetUsages) -> Image {
    Image::new(
        Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        usage,
    )
}

/// The land, the route over it, its gates, the start and the finish.
/// Where the searchlight goes is for the player to find out, and the ghost's
/// own way is drawn too.
fn paint(height: &TerrainHeight, course: &Course, kind: RaceKind) -> Vec<u8> {
    let last = course.gates.last().map_or(0.0, |gate| gate.along);
    let lap = course.lap_length();
    let end = lap.map_or(last, |long| START_LINE + long);
    let route: Vec<Vec2> = (0..=((end - START_LINE) / 8.0) as usize)
        .map(|index| course.at(START_LINE + index as f32 * 8.0).xz())
        .chain([course.at(end).xz()])
        .collect();
    let low = route.iter().copied().reduce(Vec2::min).unwrap_or_default();
    let high = route.iter().copied().reduce(Vec2::max).unwrap_or_default();
    let size = (high - low).max_element();
    let margin = if kind == RaceKind::Harvest {
        FIELDS_MARGIN
    } else {
        LEAST_MARGIN
    };
    let span = size + 2.0 * (size * MARGIN).max(margin);
    let low = (low + high - span) * 0.5;
    let mut canvas = Canvas {
        pixels: map::land(height, low, span, SIDE),
        low,
        scale: SIDE as f32 / span,
    };
    if let Some(line) = course.line.as_ref().filter(|_| !course.on_rails) {
        // Sleepers across the rails.
        let at = |along: f32| line.at(along).xz();
        for index in 0..(line.length() / 10.0) as usize {
            let along = index as f32 * 10.0;
            canvas.line(at(along), at(along + 10.0), 2.2, DARK);
            if index % 3 == 0 {
                let across = (at(along + 4.0) - at(along)).perp().normalize_or_zero();
                let reach = across * 6.0 / canvas.scale;
                canvas.line(at(along) - reach, at(along) + reach, 1.4, DARK);
            }
        }
    }
    if kind == RaceKind::Harvest {
        let across = (span / DOTS) as i32;
        for cell in (0..across).flat_map(|x| (0..across).map(move |z| IVec2::new(x, z))) {
            let at = low + (cell.as_vec2() + 0.5) * DOTS;
            let field = height.field_at(at).filter(|field| field.cover > 0.95);
            if let Some((_, share)) = field.as_ref().and_then(lies_on) {
                // Bigger where there is more.
                canvas.line(at, at, 2.0 + 7.0 * share, GATE);
            }
        }
    }
    if kind == RaceKind::Duel {
        // Dashes, straight there.
        let (from, to) = (course.at(START_LINE).xz(), course.at(last).xz());
        let dashes = (from.distance(to) / 60.0).max(1.0);
        for index in 0..dashes as usize {
            let at = |share: f32| from.lerp(to, (index as f32 + share) / dashes);
            canvas.line(at(0.0), at(0.55), 4.5, DARK);
            canvas.line(at(0.0), at(0.55), 2.4, SPECTRE);
        }
    }
    let start = course.at(START_LINE).xz();
    let forward = course.direction(START_LINE).xz();
    // Ships at anchor, told apart by bow and stern.
    for pair in course.boat.iter().flat_map(|way| way.chunks_exact(2)) {
        canvas.line(pair[0], pair[1], 2.4, SPECTRE);
    }
    if course.hidden {
        canvas.dot(start, 10.0, START);
        canvas.arrow(start + forward * 20.0 / canvas.scale, forward);
        return canvas.pixels;
    }
    for (radius, color) in [(5.5, DARK), (3.2, ROUTE)] {
        for pair in route.windows(2) {
            canvas.line(pair[0], pair[1], radius, color);
        }
    }
    let each_lap = |along: f32| along < end - 1.0;
    for gate in course.gates.iter().filter(|gate| each_lap(gate.along)) {
        canvas.dot(gate.at.xz(), 7.0, GATE);
    }
    if lap.is_none() {
        canvas.dot(start, 10.0, START);
        canvas.finish(course.at(last).xz());
    } else {
        canvas.finish(start);
    }
    // Which way it sets off.
    canvas.arrow(start + forward * 20.0 / canvas.scale, forward);
    canvas.pixels
}

struct Canvas {
    pixels: Vec<u8>,
    low: Vec2,
    /// Pixels to a metre.
    scale: f32,
}

impl Canvas {
    /// Mixes `color` in around a box, as far as `cover` says for each pixel.
    fn blend(
        &mut self,
        low: Vec2,
        high: Vec2,
        color: impl Fn(Vec2) -> Vec3,
        cover: impl Fn(Vec2) -> f32,
    ) {
        let last = SIDE as f32 - 1.0;
        let (low, high) = (low.max(Vec2::ZERO).as_uvec2(), high.min(Vec2::splat(last)));
        for y in low.y..=high.y.max(0.0) as u32 {
            for x in low.x..=high.x.max(0.0) as u32 {
                let at = Vec2::new(x as f32, y as f32) + 0.5;
                let share = cover(at).clamp(0.0, 1.0);
                if share <= 0.0 {
                    continue;
                }
                let first = ((y * SIDE + x) * 4) as usize;
                for (byte, new) in self.pixels[first..first + 3]
                    .iter_mut()
                    .zip(color(at).to_array())
                {
                    *byte = (f32::from(*byte) * (1.0 - share) + new * 255.0 * share) as u8;
                }
            }
        }
    }

    fn to_pixels(&self, at: Vec2) -> Vec2 {
        (at - self.low) * self.scale
    }

    fn line(&mut self, from: Vec2, to: Vec2, radius: f32, color: Vec3) {
        let (a, b) = (self.to_pixels(from), self.to_pixels(to));
        let along = b - a;
        self.blend(
            a.min(b) - radius - 1.0,
            a.max(b) + radius + 1.0,
            |_| color,
            |p| {
                let t = ((p - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
                radius + 0.5 - p.distance(a + along * t)
            },
        );
    }

    fn dot(&mut self, at: Vec2, radius: f32, color: Vec3) {
        self.line(at, at, radius + 2.5, DARK);
        self.line(at, at, radius, color);
    }

    /// A chequered disc.
    fn finish(&mut self, at: Vec2) {
        const RADIUS: f32 = 13.0;
        self.line(at, at, RADIUS + 2.5, DARK);
        let middle = self.to_pixels(at);
        let square = |p: Vec2| {
            let cell = ((p - middle) / 6.0).floor();
            if (cell.x + cell.y).rem_euclid(2.0) < 1.0 {
                Vec3::ONE
            } else {
                DARK
            }
        };
        self.blend(middle - RADIUS - 1.0, middle + RADIUS + 1.0, square, |p| {
            RADIUS + 0.5 - p.distance(middle)
        });
    }

    /// A solid arrowhead pointing along `forward`.
    fn arrow(&mut self, at: Vec2, forward: Vec2) {
        let middle = self.to_pixels(at);
        for (size, color) in [(14.0, DARK), (10.0, START)] {
            self.blend(
                middle - 18.0,
                middle + 18.0,
                |_| color,
                |p| {
                    let off = p - middle;
                    let (ahead, side) = (off.dot(forward), off.perp_dot(forward).abs());
                    let tip = (size - ahead - side * 1.7) / 1.97;
                    tip.min(ahead + size * 0.6) + 0.5
                },
            );
        }
    }
}
