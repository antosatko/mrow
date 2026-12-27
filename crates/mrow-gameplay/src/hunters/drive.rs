//! How the tracked hunters drive (`Crawler`): the way they find past water
//! and walls, their tracks and wheels on the ground, the trees they run down,
//! and their bodies.

use std::f32::consts::PI;

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    heading, short,
    tracks::{Gear, MOST},
};
use crate::{
    layers::GameLayer,
    railways::shove,
    terrain::{StandingProp, Terrain, TerrainChunks, WATER_LEVEL, sturdy, topple},
};

/// How fast it backs out of where it is stuck (m/s).
const BACKS: f32 = 2.4;
/// How far ahead it feels its way, and the turns it tries.
const FEELS: [f32; 2] = [5.0, 10.0];
const TRIES: [f32; 9] = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6, 2.4, -2.4];
const STEEP: f32 = 0.55;

/// Where a tracked hunter stands, and how it moves.
#[derive(Component)]
pub(super) struct Crawler {
    pub gear: &'static Gear,
    pub heading: f32,
    pub speed: f32,
    pub turning: f32,
    /// Where it stands, and the way up there, eased.
    pub at: Vec3,
    up: Vec3,
    turned: Quat,
    /// How far each road wheel is pushed up, by side, and how far each track
    /// has run.
    pub lift: [[f32; MOST]; 2],
    pub run: [f32; 2],
    /// The way and the speed it wants to go.
    course: f32,
    pub wanted: f32,
    /// Seconds it still backs out.
    backing: f32,
    /// It was killed, and stands where it is.
    pub dead: bool,
    /// How much quicker than usual it gains speed and turns.
    pub haste: f32,
}

impl Crawler {
    pub fn new(gear: &'static Gear, at: Vec3, heading: f32) -> Self {
        Self {
            gear,
            heading,
            speed: 0.0,
            turning: 0.0,
            at,
            up: Vec3::Y,
            turned: Quat::from_rotation_y(heading),
            lift: default(),
            run: default(),
            course: heading,
            wanted: 0.0,
            backing: 0.0,
            dead: false,
            haste: 1.0,
        }
    }

    /// Takes the clear way nearest to the one to `goal`. Without one it backs
    /// out, and returns false.
    pub fn steer(&mut self, terrain: &Terrain, spatial: &SpatialQuery, goal: Vec2) -> bool {
        let way = self.way(terrain, spatial, goal);
        match way {
            Some(way) => self.course = way,
            None => self.backing = 2.5,
        }
        way.is_some()
    }

    /// Puts it somewhere else, going that way.
    pub fn move_to(&mut self, at: Vec3, heading: f32) {
        (self.at, self.heading, self.course) = (at, heading, heading);
        self.turned = Quat::from_rotation_y(heading);
        self.backing = 0.0;
    }

    /// The same in reverse, with its front to what it leaves; `wanted` must
    /// then be below 0. Without a way it changes nothing.
    pub fn withdraw(&mut self, terrain: &Terrain, spatial: &SpatialQuery, goal: Vec2) -> bool {
        let way = self.way(terrain, spatial, goal);
        if let Some(way) = way {
            self.course = short(way + PI);
        }
        way.is_some()
    }

    fn way(&self, terrain: &Terrain, spatial: &SpatialQuery, goal: Vec2) -> Option<f32> {
        let course = heading((goal - self.at.xz()).extend(0.0).xzy());
        let mut ways = TRIES.into_iter().map(|turn| course + turn);
        ways.find(|way| free(terrain, spatial, self.at, *way))
    }
}

/// Whether one can stand at `at`: dry, off places and roads, not steep.
pub(super) fn fit_for(terrain: &Terrain, chunks: &TerrainChunks, at: Vec2) -> bool {
    let height = &terrain.height;
    chunks.ready_around(at.extend(0.0).xzy(), 0)
        && height.height(at.x, at.y) > WATER_LEVEL + 0.6
        && !height.on_site(at, 8.0)
        && !height.near_water(at, 4.0)
        && height.normal(at.x, at.y, 3.0).y > 0.88
}

/// Whether the way at `turn` is clear of water, walls and cliffs.
fn free(terrain: &Terrain, spatial: &SpatialQuery, from: Vec3, turn: f32) -> bool {
    let way = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
    let height = &terrain.height;
    let open = FEELS.into_iter().all(|far| {
        let at = (from + way * far).xz();
        let ground = height.height(at.x, at.y);
        ground > WATER_LEVEL + 0.4
            && (ground - from.y).abs() < STEEP * far
            && !height.near_water(at, 1.5)
            && (!height.on_site(at, 4.0) || height.on_site(from.xz(), 4.0))
    });
    let filter = SpatialQueryFilter::from_mask(GameLayer::Ground);
    open && Dir3::new(way).is_ok_and(|way| {
        spatial
            .cast_ray(from + Vec3::Y * 1.3, way, FEELS[1], true, &filter)
            .is_none_or(|hit| hit.normal.y.abs() > 0.6)
    })
}
/// Drives it on over the ground, each road wheel on what is under it, and
/// knocks down what stands in its way.
#[allow(clippy::type_complexity)]
pub(super) fn drive(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    terrain: Res<Terrain>,
    spatial: SpatialQuery,
    colliders: Query<&ColliderOf>,
    props: Query<(&StandingProp, &GlobalTransform)>,
    mut crawlers: Query<&mut Crawler>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
    let standing = SpatialQueryFilter::from_mask(GameLayer::Prop);
    for mut crawler in &mut crawlers {
        let gear = crawler.gear;
        crawler.backing = (crawler.backing - dt).max(0.0);
        let off = short(crawler.course - crawler.heading);
        let (speed, turning) = if crawler.dead {
            (0.0, 0.0)
        } else if crawler.backing > 0.0 {
            (-BACKS, 0.2)
        } else {
            // It turns where it stands when it must turn far.
            let share = (1.0 - off.abs() / 0.9).clamp(0.0, 1.0);
            let turning = if crawler.wanted != 0.0 {
                off * 1.6 * crawler.haste
            } else {
                0.0
            };
            (
                crawler.wanted * share,
                turning.clamp(-gear.swing * crawler.haste, gear.swing * crawler.haste),
            )
        };
        let gain = gear.gain * crawler.haste * dt;
        crawler.speed += (speed - crawler.speed).clamp(-2.0 * gain, gain);
        crawler.turning += (turning - crawler.turning).clamp(-gain, gain);
        crawler.heading = short(crawler.heading + crawler.turning * dt);
        let flat = Quat::from_rotation_y(crawler.heading);
        let ahead = flat * Vec3::NEG_Z;
        let step = ahead * crawler.speed * dt;
        crawler.at += step;
        let (speed, turning) = (crawler.speed, crawler.turning);
        for (side, x) in [-gear.track, gear.track].into_iter().enumerate() {
            // The outer track of a turn runs farther.
            crawler.run[side] += (speed + turning * x) * dt;
        }

        // The ground under every wheel, and the plane that fits it best.
        let mut heights = [[0.0; MOST]; 2];
        let wheels = gear.wheels.len() as f32;
        let centre = gear.wheels.iter().sum::<f32>() / wheels;
        let (mut middle, mut rise, mut spread) = (0.0, 0.0, 0.0);
        for (side, x) in [-gear.track, gear.track].into_iter().enumerate() {
            for (i, along) in gear.wheels.iter().copied().enumerate() {
                let over = crawler.at + flat * Vec3::new(x, 2.2, -along);
                let hit = spatial.cast_ray(over, Dir3::NEG_Y, 7.0, true, &ground);
                let high = hit.map_or_else(
                    || terrain.height.height(over.x, over.z),
                    |hit| over.y - hit.distance,
                );
                heights[side][i] = high;
                middle += high / (2.0 * wheels);
                rise += high * (along - centre);
                spread += (along - centre).powi(2);
            }
        }
        let climb = rise / spread;
        // From the wheels' middle to the origin, which is ahead of it.
        let middle = middle - climb * centre;
        let level = |side: usize| heights[side].iter().sum::<f32>() / wheels;
        let lean = (level(1) - level(0)) / (2.0 * gear.track);
        let up = (flat * Vec3::new(-lean, 1.0, climb)).normalize_or(Vec3::Y);
        let ease = 1.0 - (-7.0 * dt).exp();
        crawler.up = crawler.up.lerp(up, ease).normalize_or(Vec3::Y);
        crawler.at.y += (middle - crawler.at.y) * (1.0 - (-14.0 * dt).exp());
        for side in 0..2 {
            for (i, along) in gear.wheels.iter().copied().enumerate() {
                let x = if side == 0 { -1.0 } else { 1.0 } * gear.track;
                let plane = middle + climb * along + lean * x;
                let lift = (heights[side][i] - plane).clamp(-gear.travel, gear.travel);
                let now = crawler.lift[side][i];
                crawler.lift[side][i] = now + (lift - now) * ease;
            }
        }
        let turned = Quat::from_rotation_arc(Vec3::Y, crawler.up) * flat;
        crawler.turned = turned;

        if speed.abs() < 0.4 {
            continue;
        }
        let shape = Collider::cuboid(gear.bulk.x, gear.bulk.y, gear.bulk.z);
        let at = crawler.at + Vec3::Y * (gear.bulk.y / 2.0 + 0.5) + ahead * 0.3 * speed.signum();
        for collider in spatial.shape_intersections(&shape, at, turned, &standing) {
            let root = colliders.get(collider).map_or(collider, |of| of.body);
            if let Ok((prop, global)) = props.get(root)
                && !sturdy(prop.kind)
            {
                let push = ahead * speed * 0.7 + Vec3::Y * 0.4;
                topple(&mut commands, root, collider, global, *prop, push);
            }
        }
    }
}

/// Puts its body where it drove. This is apart from `drive`, whose rays read
/// where every body is.
pub(super) fn place(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut crawlers: Query<(
        &Crawler,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    for (crawler, mut position, mut rotation, mut velocity, mut spin) in &mut crawlers {
        shove(
            (crawler.at, crawler.turned),
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );
    }
}
