//! Wrecks that sleep: buried under the sea floor, with a faint glow over them
//! by night that teases the fight.

use bevy::prelude::*;

use super::{Fight, GLOW, LUMENS, Ship, Stage, WAKING, Wrecked};
use crate::{
    environment::MistLamp,
    reefs::Coasts,
    terrain::{Terrain, WATER_LEVEL},
    visits::Visits,
    weather::Weather,
};

/// The glow over a wreck that sleeps, as a share of that: with the lighthouse
/// lit and out.
const LURE: (f32, f32) = (0.12, 0.3);
/// How far under the sea floor the big one and a gunboat are buried, down to
/// their keels: more than they are high.
const BURIED: (f32, f32) = (14.0, 7.0);

/// The glow over the sea where a wreck of this coast is buried.
#[derive(Component)]
pub(super) struct Lure(IVec2);

/// Puts new wrecks under the sea floor, out of sight, and a glow over them.
pub(super) fn bury(
    terrain: Res<Terrain>,
    wrecks: Query<(&Ship, &Wrecked, &ChildOf), Added<Wrecked>>,
    parents: Query<&ChildOf>,
    mut places: Query<(&mut Transform, &mut Visibility)>,
    mut commands: Commands,
) {
    for (ship, wreck, hull) in &wrecks {
        let hull = hull.parent();
        let Ok(root) = parents.get(hull).map(ChildOf::parent) else {
            continue;
        };
        let Ok(frame) = places.get(root).map(|(place, _)| *place) else {
            continue;
        };
        let Ok((mut place, mut shown)) = places.get_mut(hull) else {
            continue;
        };
        let (half, high) = match ship.big() {
            true => (25.0, BURIED.0),
            false => (10.0, BURIED.1),
        };
        let lies = frame * *place;
        let floor = [-half, 0.0, half]
            .map(|along| lies.transform_point(Vec3::Z * along))
            .map(|at| terrain.height.height(at.x, at.z))
            .into_iter()
            .fold(WATER_LEVEL, f32::min);
        *shown = Visibility::Hidden;
        place.translation.y = floor - high - frame.translation.y;
        commands.spawn((
            Name::new("Glow over a wreck"),
            Lure(wreck.0),
            PointLight {
                color: GLOW.into(),
                intensity: 0.0,
                range: 45.0,
                ..default()
            },
            MistLamp {
                tint: GLOW,
                strength: 0.0,
            },
            Transform::from_translation(place.translation.with_y(1.5)),
            ChildOf(root),
        ));
    }
}

/// Lets the glow over sleeping wrecks breathe by night, brighter once the
/// lighthouse is out. It flares as they wake and is gone once they are up.
pub(super) fn breathe(
    time: Res<Time>,
    fight: Res<Fight>,
    coasts: Res<Coasts>,
    weather: Res<Weather>,
    visits: Res<Visits>,
    mut lures: Query<(&Lure, &mut PointLight, &mut MistLamp, &GlobalTransform)>,
) {
    let night = weather.day().night;
    let now = time.elapsed_secs_wrapped();
    for (Lure(coast), mut light, mut mist, at) in &mut lures {
        let share = if fight.coast == Some(*coast) {
            match fight.stage {
                Stage::Waking => 1.0 - fight.clock / WAKING,
                _ => 0.0,
            }
        } else if visits.laid(*coast, weather.tonight()) || visits.rested(*coast) {
            0.0
        } else if coasts.dark(*coast) {
            LURE.1 * night
        } else {
            LURE.0 * night
        };
        // Each in its own time.
        let breath = 0.65 + 0.35 * (now * 0.7 + at.translation().x).sin();
        let share = share.max(0.0) * breath;
        light.intensity = LUMENS * share;
        mist.strength = 5.0 * share;
    }
}
