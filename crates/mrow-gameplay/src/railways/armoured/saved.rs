//! The armoured train in a save: what is kept of one that has been called,
//! and bringing it back from where it was once the game is loaded.

use std::str::SplitWhitespace;

use bevy::{ecs::system::SystemParam, prelude::*};

use super::{FAST, MAKE_UP, Raid, Run, Stage, Wagon, spawn};
use crate::{
    bosses::Plated,
    mode::GameMode,
    places::clock_key,
    railways::{route::Route, trains::Cleared},
    terrain::Terrain,
    utilities::{Utilities, Utility},
};

/// Whether no wagon that can fight has any of that health left.
fn disarmed(wagons: &[f32; MAKE_UP.len()]) -> bool {
    (wagons.iter().zip(MAKE_UP)).all(|(health, (kind, ..))| *health <= 0.0 || !kind.armed())
}

/// A train on its way, or beaten with the engineers' repair kit still on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SavedRaid {
    /// The station it was called to, as `Visits` knows it.
    pub(crate) station: IVec2,
    pub(crate) side: f32,
    pub(crate) facing: f32,
    pub(crate) way: f32,
    pub(crate) x: f32,
    pub(crate) roused: bool,
    /// Health left of each wagon, 0 if broken; none before it has come.
    pub(crate) wagons: Option<[f32; MAKE_UP.len()]>,
}

impl SavedRaid {
    /// Its line in a save, after the key.
    pub(crate) fn text(&self) -> String {
        let wagons: String = (self.wagons.iter().flatten())
            .map(|health| format!(" {health}"))
            .collect();
        format!(
            "{} {} {} {} {} {} {}{wagons}",
            self.station.x,
            self.station.y,
            self.side,
            self.facing,
            self.way,
            self.x,
            u8::from(self.roused),
        )
    }

    pub(crate) fn parse(parts: &mut SplitWhitespace) -> Option<Self> {
        let station = IVec2::new(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let mut number = || {
            let value: f32 = parts.next()?.parse().ok()?;
            value.is_finite().then_some(value)
        };
        let [side, facing, way] = [number()?, number()?, number()?].map(f32::signum);
        let (x, roused) = (number()?, number()? > 0.0);
        let mut wagons = [0.0; MAKE_UP.len()];
        let mut come = false;
        for (health, (kind, ..)) in wagons.iter_mut().zip(MAKE_UP) {
            let Some(left) = number() else {
                break;
            };
            *health = left.clamp(0.0, kind.health());
            come = true;
        }
        Some(Self {
            station,
            side,
            facing,
            way,
            x,
            roused,
            wagons: come.then_some(wagons),
        })
    }
}

/// The train of the save being loaded, until play begins.
#[derive(Resource, Default)]
pub(crate) struct Returning(pub(crate) Option<SavedRaid>);

/// The train as it is now, for a save.
#[derive(SystemParam)]
pub(crate) struct RaidSnapshot<'w, 's> {
    raid: Res<'w, Raid>,
    wagons: Query<'w, 's, (&'static Wagon, Option<&'static Plated>)>,
    utilities: Res<'w, Utilities>,
}

impl RaidSnapshot<'_, '_> {
    pub(crate) fn saved(&self) -> Option<SavedRaid> {
        let run = self.raid.0.as_ref()?;
        if run.stage == Stage::Won && self.utilities.owns(Utility::RepairKit) {
            return None;
        }
        let mut wagons = None;
        for (wagon, hull) in &self.wagons {
            let left = hull.map_or(0.0, |hull| hull.health.max(0.0));
            wagons.get_or_insert([0.0; MAKE_UP.len()])[wagon.index] = left;
        }
        Some(SavedRaid {
            station: clock_key(&run.stop),
            side: run.side,
            facing: run.facing,
            way: run.way,
            x: run.x,
            roused: run.roused,
            wagons,
        })
    }
}

/// Forgets the train of the last game, and brings on that of the save. The
/// other trains have fled its lines already.
pub(super) fn resume(
    mut raid: ResMut<Raid>,
    mut cleared: ResMut<Cleared>,
    mut returning: ResMut<Returning>,
    mode: Res<GameMode>,
    terrain: Res<Terrain>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    raid.0 = None;
    *cleared = default();
    let Some(saved) = returning.0.take().filter(|_| mode.has_enemies()) else {
        return;
    };
    let at = saved.station.as_vec2();
    let lines = terrain.height.railways.lines_near(at, at, &terrain.height);
    let stop =
        (lines.iter().flat_map(|line| line.stops)).find(|stop| clock_key(stop) == saved.station);
    let Some((stop, route)) = stop.and_then(|stop| Some((stop, Route::through(&stop, &terrain)?)))
    else {
        warn!("No station at {at}: the armoured train is not brought back");
        return;
    };
    let [back, front] = route.ends();
    let x = saved.x.clamp(back, front);
    *cleared = Cleared::track(route.clone(), saved.side, x, saved.way);
    let run = Run {
        stop,
        route,
        side: saved.side,
        facing: saved.facing,
        way: saved.way,
        stage: match saved.wagons {
            Some(wagons) if disarmed(&wagons) => Stage::Won,
            Some(_) => Stage::Running,
            None => Stage::Called,
        },
        roused: saved.roused,
        met: false,
        clock: 0.0,
        rested: 0.0,
        x,
        speed: if saved.wagons.is_some() { 0.0 } else { FAST },
        braked: false,
    };
    for (index, health) in saved.wagons.into_iter().flatten().enumerate() {
        spawn(
            &mut commands,
            &server,
            &run,
            Wagon::new(index, health),
            health,
        );
    }
    info!("The armoured train at {} is back", stop.middle);
    raid.0 = Some(run);
}
