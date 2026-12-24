//! Towns under siege: on some days raiders come at a town in waves and make
//! for its market. Those the player does not draw off wear down the town's
//! hold. Beating every wave earns a discount in its shops for good; a town
//! that falls keeps its shops shut for the day (`Visits`).

use bevy::prelude::*;

use super::{Danger, Enemy, EnemyOrders, EnemyRng, Home, Mood, Raider, guards, spawn_raider};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    notifications::GameNotice,
    shops::Scrap,
    terrain::{Site, SiteKind, SiteMap, SplitMix, Terrain, TerrainChunks},
    vehicle::VehicleModel,
    visits::Visits,
    weather::Weather,
};

/// Chance that a town the player has not saved yet is attacked on a day.
const CHANCE: f32 = 0.35;
/// Raiders in each wave, and one more in all for so many threat levels, up to
/// so many.
const WAVES: [usize; 3] = [2, 3, 4];
const LEVELS_PER_RAIDER: usize = 5;
const MOST_EXTRA: usize = 2;
/// Seconds before the first wave, and between two.
const WARNING: f32 = 8.0;
const REST: f32 = 6.0;
/// Seconds between looks for room for the next raider.
const LOOK: f32 = 0.5;
/// How far from the market raiders come in, at least, and how near it (m)
/// they do damage.
const COMES_IN: f32 = 70.0;
const AT_MARKET: f32 = 40.0;
/// What one of them there takes off the town's hold in a second.
const WEAR: f32 = 0.007;
/// Beyond this far from the market (m) the player is too far off for raiders
/// to be there, and this far the town is left to its fate.
const OUT_OF_REACH: f32 = 280.0;
const DESERTED: f32 = 650.0;
/// Scrap for a town saved.
const REWARD: u32 = 100;

/// The siege going on, if any. Not saved: a game loaded that day has it start
/// over.
#[derive(Resource, Debug, Default)]
pub struct Siege(Option<Assault>);

#[derive(Debug)]
struct Assault {
    site: Site,
    post: IVec2,
    /// Waves that have come, and raiders left of the last one.
    wave: usize,
    left: usize,
    /// Seconds until the next wave, and until the next look for room.
    rest: f32,
    look: f32,
    /// What is left of the town's hold, from 0 to 1.
    hold: f32,
}

/// How a siege stands, for the HUD.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    /// The wave fought, or 0 before the first.
    pub wave: usize,
    pub waves: usize,
    pub left: usize,
    pub hold: f32,
}

impl Siege {
    pub fn front(&self) -> Option<Front> {
        self.0.as_ref().map(|assault| Front {
            wave: assault.wave,
            waves: WAVES.len(),
            left: assault.left,
            hold: assault.hold,
        })
    }

    /// Strikes a dead raider off.
    pub(super) fn fallen(&mut self) {
        if let Some(assault) = &mut self.0 {
            assault.left = assault.left.saturating_sub(1);
        }
    }
}

/// Whether raiders attack `site` on a day, instead of holding it.
pub(super) fn due(site: &Site, today: u32, visits: &Visits) -> bool {
    let region = SiteMap::region_of(site.center);
    let mut lot = SplitMix::from_key(site.seed ^ u64::from(today) << 40 ^ 0x51E6_E000);
    site.kind == SiteKind::Town
        && lot.unit() < CHANCE
        && !visits.rescued(region)
        && !visits.sacked(region, today)
        && !visits.cleared(guards::key(site), today)
}

/// What the end of a siege changes.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Outcome<'w> {
    visits: ResMut<'w, Visits>,
    posts: ResMut<'w, guards::Posts>,
    scrap: ResMut<'w, Scrap>,
    notices: MessageWriter<'w, GameNotice>,
    cues: MessageWriter<'w, SoundCue>,
}

/// Starts a siege as the player drives into a town that is due one, sends its
/// waves, and ends it.
#[allow(clippy::too_many_arguments)]
pub(super) fn lay_siege(
    mut commands: Commands,
    time: Res<Time>,
    (terrain, chunks): (Res<Terrain>, Res<TerrainChunks>),
    spatial: avian3d::prelude::SpatialQuery,
    (weather, danger): (Res<Weather>, Res<Danger>),
    mut orders: ResMut<EnemyOrders>,
    mut rng: ResMut<EnemyRng>,
    mut siege: ResMut<Siege>,
    mut outcome: Outcome,
    cars: Query<&Transform, With<Car>>,
    mut enemies: Query<(&mut Enemy, &Transform), Without<Car>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let here = car.translation.xz();
    let today = weather.today();
    let Some(assault) = &mut siege.0 else {
        let ordered = std::mem::take(&mut orders.siege);
        if !chunks.ready_around(car.translation, 0) {
            return;
        }
        let town = (terrain.height.place_at(here)).filter(|site| site.kind == SiteKind::Town);
        let Some(site) = town else {
            return;
        };
        if ordered || (!orders.stay_away && due(&site, today, &outcome.visits)) {
            info!("Raiders attack the town at {:?}", site.shop);
            siege.0 = Some(Assault {
                post: guards::key(&site),
                site,
                wave: 0,
                left: 0,
                rest: WARNING,
                look: 0.0,
                hold: 1.0,
            });
            outcome.notices.write(GameNotice::Besieged);
            outcome.cues.write(SoundCue::flat(Sfx::Horn));
        }
        return;
    };
    let dt = time.delta_secs();
    let market = assault.site.shop;
    let region = SiteMap::region_of(assault.site.center);

    let (mut alive, mut at_market) = (0, 0);
    for (enemy, place) in &enemies {
        if !enemy.home.is_some_and(|home| home.siege) {
            continue;
        }
        alive += 1;
        if enemy.mood != Mood::Hunting && place.translation.xz().distance(market) < AT_MARKET {
            at_market += 1;
        }
    }
    // Raiders are only there where the land is, round the player. With the
    // market out of reach, those of the wave not in sight count as being at it.
    let away =
        here.distance(market) > OUT_OF_REACH || !chunks.ready_around(market.extend(0.0).xzy(), 0);
    if away {
        at_market += assault.left.saturating_sub(alive);
    }
    assault.hold -= WEAR * at_market as f32 * dt;
    if assault.hold <= 0.0 || here.distance(market) > DESERTED {
        // Those left stay on as the town's guards.
        for (mut enemy, _) in &mut enemies {
            if let Some(home) = &mut enemy.home {
                home.siege = false;
            }
        }
        outcome.posts.hold(assault.post, alive);
        outcome.visits.sack(region, today);
        outcome.notices.write(GameNotice::TownLost);
        siege.0 = None;
        return;
    }
    if assault.left == 0 {
        if assault.wave == WAVES.len() {
            outcome.visits.rescue(region);
            outcome.visits.clear(assault.post, today);
            outcome.scrap.0 += REWARD;
            outcome
                .notices
                .write(GameNotice::TownSaved { scrap: REWARD });
            outcome.cues.write(SoundCue::flat(Sfx::Purchase));
            siege.0 = None;
            return;
        }
        assault.rest -= dt;
        if assault.rest <= 0.0 {
            let extra = (danger.threat() / LEVELS_PER_RAIDER).min(MOST_EXTRA);
            assault.left = WAVES[assault.wave] + extra;
            assault.wave += 1;
            assault.rest = REST;
        }
        return;
    }
    // One at a time, so they never appear inside each other. Any that got lost
    // on the way are sent again.
    assault.look -= dt;
    if away || alive >= assault.left || assault.look > 0.0 {
        return;
    }
    assault.look = LOOK;
    let model = rng.pick(&VehicleModel::ALL);
    let found = guards::place_for(
        &terrain,
        &chunks,
        &spatial,
        &assault.site,
        &mut rng,
        model,
        |at| at.distance(market) > COMES_IN && guards::out_of_the_way(at, here),
    );
    let Some((at, yaw)) = found else {
        return;
    };
    let goal = market + Vec2::from_angle(rng.next() * std::f32::consts::TAU) * 14.0;
    let ground = terrain.height.height(goal.x, goal.y);
    let home = Home {
        post: assault.post,
        at: goal.extend(ground).xzy(),
        siege: true,
    };
    let raider = Raider {
        model,
        at,
        yaw,
        home: Some(home),
    };
    spawn_raider(&mut commands, &mut rng, danger.threat(), raider);
}
