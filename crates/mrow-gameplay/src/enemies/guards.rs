//! Which places of interest raiders hold, how many are left at each, and
//! when they wake: they stand about until they see the player or are shot
//! at, call the others near them, and go back once the player has left. A
//! place whose guards are all dead stays empty for the day (`Visits`).

use std::collections::HashMap;

use avian3d::prelude::*;
use bevy::{ecs::system::SystemParam, prelude::*};

use super::{
    CLEARED_BOUNTY, Danger, Enemy, EnemyOrders, EnemyRng, Home, Mood, Raider, room_for, siege,
    siege::Siege, spawn_raider,
};
use crate::{
    DriveRules,
    car::Car,
    layers::GameLayer,
    notifications::GameNotice,
    shops::Scrap,
    terrain::{Site, SiteKind, SplitMix, Terrain, TerrainChunks},
    utilities::UtilitySlots,
    vehicle::VehicleModel,
    visits::Visits,
    weather::Weather,
};

/// Seconds between looks around for places and room for guards.
const LOOK: f32 = 0.5;
/// How far from the player places are looked for, and how many ways.
const RINGS: [f32; 3] = [0.0, 150.0, 300.0];
const WAYS: usize = 14;
/// Nearest and farthest from the player that a guard appears.
const APPEARS: (f32, f32) = (85.0, 300.0);
/// A place this far off is forgotten, and full again if any guard lives.
const FORGOTTEN: f32 = 900.0;
/// One more guard at every place for this many threat levels, up to so many.
const LEVELS_PER_GUARD: usize = 4;
const MOST_EXTRA: usize = 3;
/// How near the player wakes a guard that sees them, and one that does not, on
/// a clear day; weather shortens both (`Look::sight`, `Look::hearing`).
const SEES: f32 = 95.0;
const HEARS: f32 = 28.0;
/// How far a waking guard is heard by the others.
const CALLS: f32 = 90.0;
/// How far past the edge of their place guards follow the player.
const LEASH: f32 = 190.0;

/// The raiders still alive at one place.
struct Post {
    site: Site,
    left: usize,
}

/// The places near the player that are or were guarded, by `key`.
#[derive(Resource, Default)]
pub(super) struct Posts {
    held: HashMap<IVec2, Post>,
    wait: f32,
}

pub(super) fn key(site: &Site) -> IVec2 {
    site.center.round().as_ivec2()
}

/// How likely a place is held on a day, and by how many.
fn garrison(kind: SiteKind) -> (f32, usize) {
    match kind {
        SiteKind::Warehouse => (0.9, 3),
        SiteKind::Town => (0.85, 5),
        SiteKind::GasStation => (0.5, 2),
        SiteKind::Farm => (0.6, 2),
        SiteKind::Station => (0.5, 1),
    }
}

impl Posts {
    /// Leaves `count` guards at a place.
    pub(super) fn hold(&mut self, post: IVec2, count: usize) {
        if let Some(post) = self.held.get_mut(&post) {
            post.left = count;
        }
    }

    /// How far from its middle the guards of a place follow the player.
    fn reach(&self, post: IVec2) -> Option<(Vec2, f32)> {
        let site = &self.held.get(&post)?.site;
        Some((site.center, site.radius() + LEASH))
    }
}

/// What a dead guard changes.
#[derive(SystemParam)]
pub(super) struct Ledger<'w> {
    posts: ResMut<'w, Posts>,
    visits: ResMut<'w, Visits>,
    weather: Res<'w, Weather>,
    siege: ResMut<'w, Siege>,
    pub(super) scrap: ResMut<'w, Scrap>,
    pub(super) notices: MessageWriter<'w, GameNotice>,
}

impl Ledger<'_> {
    /// Strikes a guard off; the last one of a place pays for all of it.
    pub(super) fn fallen(&mut self, home: &Home) {
        if home.siege {
            self.siege.fallen();
            return;
        }
        let Some(post) = self.posts.held.get_mut(&home.post) else {
            return;
        };
        post.left = post.left.saturating_sub(1);
        if post.left == 0 {
            self.visits.clear(home.post, self.weather.today());
            self.scrap.0 += CLEARED_BOUNTY;
            self.notices.write(GameNotice::Cleared {
                scrap: CLEARED_BOUNTY,
            });
        }
    }
}

/// Finds the places round the player and puts their guards there.
#[allow(clippy::too_many_arguments)]
pub(super) fn post_guards(
    mut commands: Commands,
    time: Res<Time>,
    rules: Res<DriveRules>,
    orders: Res<EnemyOrders>,
    (terrain, chunks, spatial): (Res<Terrain>, Res<TerrainChunks>, SpatialQuery),
    (visits, weather): (Res<Visits>, Res<Weather>),
    mut danger: ResMut<Danger>,
    mut rng: ResMut<EnemyRng>,
    mut posts: ResMut<Posts>,
    cars: Query<&Transform, With<Car>>,
    enemies: Query<&Enemy>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    if orders.stay_away {
        return;
    }
    danger.elapsed += time.delta_secs() * rules.threat.pace();
    posts.wait -= time.delta_secs();
    if posts.wait > 0.0 {
        return;
    }
    posts.wait = LOOK;
    let here = car.translation.xz();
    let threat = danger.threat();
    let today = weather.today();

    // Only where the ground stands, so that all there is to know of it has
    // been worked out already.
    let turn = rng.next();
    for ring in RINGS {
        for way in 0..if ring > 0.0 { WAYS } else { 1 } {
            let angle = std::f32::consts::TAU * (way as f32 + turn) / WAYS as f32;
            let at = here + Vec2::from_angle(angle) * ring;
            if !chunks.ready_around(at.extend(0.0).xzy(), 0) {
                continue;
            }
            let Some(site) = terrain.height.place_at(at) else {
                continue;
            };
            posts.held.entry(key(&site)).or_insert_with(|| {
                let (chance, count) = garrison(site.kind);
                let mut lot = SplitMix::from_key(site.seed ^ u64::from(today) << 40);
                let held = lot.unit() < chance
                    && !visits.cleared(key(&site), today)
                    && !siege::due(&site, today, &visits);
                let extra = (threat / LEVELS_PER_GUARD).min(MOST_EXTRA);
                Post {
                    left: if held { count + extra } else { 0 },
                    site,
                }
            });
        }
    }
    posts
        .held
        .retain(|_, post| post.site.center.distance(here) < FORGOTTEN + post.site.radius());

    for (&key, post) in &posts.held {
        let alive = (enemies.iter())
            .filter(|enemy| (enemy.home).is_some_and(|home| home.post == key && !home.siege))
            .count();
        // One at a time, so they never appear inside each other.
        if alive >= post.left {
            continue;
        }
        let model = rng.pick(&VehicleModel::ALL);
        let found = place_for(
            &terrain,
            &chunks,
            &spatial,
            &post.site,
            &mut rng,
            model,
            |at| out_of_the_way(at, here),
        );
        if let Some((at, yaw)) = found {
            let raider = Raider {
                model,
                at,
                yaw,
                home: Some(Home {
                    post: key,
                    at,
                    siege: false,
                }),
            };
            spawn_raider(&mut commands, &mut rng, threat, raider);
        }
    }
}

/// Whether a raider may appear at `at` with the player at `here`: not under
/// their nose, nor so far off that it is lost.
pub(super) fn out_of_the_way(at: Vec2, here: Vec2) -> bool {
    (APPEARS.0..APPEARS.1).contains(&at.distance(here))
}

/// A free spot of `site` for a `model`, and which way it faces there, if a few
/// tries find one that `suits`.
pub(super) fn place_for(
    terrain: &Terrain,
    chunks: &TerrainChunks,
    spatial: &SpatialQuery,
    site: &Site,
    rng: &mut EnemyRng,
    model: VehicleModel,
    suits: impl Fn(Vec2) -> bool,
) -> Option<(Vec3, f32)> {
    (0..10).find_map(|_| {
        let (at, yaw) = spot(terrain, site, rng).filter(|(at, _)| suits(*at))?;
        let at = room_for(terrain, chunks, model, at)?;
        clear(spatial, model, at, yaw).then_some((at, yaw))
    })
}

/// Somewhere a guard of `site` may stand: beside the middle of a town's
/// street, or anywhere on another place's yard.
fn spot(terrain: &Terrain, site: &Site, rng: &mut EnemyRng) -> Option<(Vec2, f32)> {
    if site.kind == SiteKind::Town {
        let town = terrain.height.town_near(site.center)?;
        let (from, to) = town.stretch(rng.next())?;
        let along = (to - from).normalize_or(Vec2::X);
        let at = from.lerp(to, 0.3 + 0.4 * rng.next()) + along.perp() * 1.6;
        return Some((at, (-along.x).atan2(-along.y)));
    }
    let angle = rng.next() * std::f32::consts::TAU;
    let off = site.radius() * (0.25 + 0.75 * rng.next());
    let at = site.center + Vec2::from_angle(angle) * off;
    Some((at, rng.next() * std::f32::consts::TAU))
}

/// Whether nothing solid stands where the car would.
fn clear(spatial: &SpatialQuery, model: VehicleModel, at: Vec3, yaw: f32) -> bool {
    let half = model.spec().body_half_size;
    let shape = Collider::cuboid(half.x * 2.0 + 0.8, 0.9, half.z * 2.0 + 0.8);
    let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop]);
    let turned = Quat::from_rotation_y(yaw);
    spatial
        .shape_intersections(&shape, at + Vec3::Y * 0.4, turned, &filter)
        .is_empty()
}

/// Wakes guards that notice the player and those near them, and sends them
/// home when the player has got away.
pub(super) fn rouse(
    posts: Res<Posts>,
    weather: Res<Weather>,
    slots: Res<UtilitySlots>,
    cars: Query<&Transform, With<Car>>,
    mut guards: Query<(&mut Enemy, &Transform), Without<Car>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let player = car.translation;
    let look = weather.look();
    let (sees, hears) = (SEES * look.sight() * slots.shown(), HEARS * look.hearing());
    let mut calls = Vec::new();
    for (mut enemy, place) in &mut guards {
        let Some(home) = enemy.home else {
            continue;
        };
        let near = posts
            .reach(home.post)
            .is_some_and(|(center, reach)| center.distance(player.xz()) < reach);
        let off = place.translation.distance(player);
        let noticed = off < hears || enemy.hurt || (enemy.sees && off < sees);
        enemy.hurt = false;
        if enemy.mood == Mood::Hunting {
            if !near {
                enemy.mood = Mood::Returning;
            }
        } else if near && noticed {
            enemy.mood = Mood::Hunting;
            calls.push((home.post, place.translation));
        }
    }
    for (post, from) in calls {
        for (mut enemy, place) in &mut guards {
            if enemy.home.is_some_and(|home| home.post == post)
                && place.translation.distance(from) < CALLS
            {
                enemy.mood = Mood::Hunting;
            }
        }
    }
}
