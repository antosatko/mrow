//! Taking the car to what `tp` names: where that is, and holding the car
//! there until the land around it has loaded.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{ConsoleOutcome, TeleportTarget, pace::Pace, search};
use crate::{
    car::{Car, heading, upright},
    terrain::{
        BIG_RIVER_WIDTH, Biome, SiteKind, Terrain, TerrainChunks, TerrainHeight, WATER_LEVEL,
    },
};

/// Height above the ground the car is dropped from after a teleport.
const DROP: f32 = 1.5;

/// Where a teleported car is held until the chunks around it have loaded,
/// so it does not fall through ground that has no collider yet.
#[derive(Resource, Debug, Default)]
pub struct TeleportHold(pub(super) Option<Transform>);

impl TeleportHold {
    /// Whether a car is still held for its destination to load.
    pub fn waiting(&self) -> bool {
        self.0.is_some()
    }

    /// Holds the car at `place` until the land there has loaded.
    pub fn hold_at(&mut self, place: Transform) {
        self.0 = Some(place);
    }
}

/// Finds `target` near the car and sets the car to be held there.
pub(super) fn teleport(
    target: TeleportTarget,
    car: &Transform,
    terrain: &Terrain,
    hold: &mut TeleportHold,
) -> ConsoleOutcome {
    let from = car.translation.xz();
    let yaw = heading(car.rotation);
    let Some((at, yaw)) = find(target, &terrain.height, from, yaw, &Pace::free()) else {
        return ConsoleOutcome::NotFound(target);
    };
    hold.0 = Some(dropped_at(&terrain.height, at, yaw));
    ConsoleOutcome::Teleported {
        target,
        distance: from.distance(at),
    }
}

/// Where `target` nearest `from` is, and the heading to face there; `yaw`
/// is kept where the target has no way in. `None` also when `pace` stops
/// the search.
pub(super) fn find(
    target: TeleportTarget,
    height: &TerrainHeight,
    from: Vec2,
    yaw: f32,
    pace: &Pace,
) -> Option<(Vec2, f32)> {
    match target {
        TeleportTarget::Biome(Biome::Spires) => search::spires_shore(height, from),
        TeleportTarget::Biome(Biome::Reefs) => search::reefs(height, from),
        TeleportTarget::Lighthouse => search::lighthouse(height, from),
        TeleportTarget::Harpoon => search::harpoon(height, from),
        TeleportTarget::Biome(biome) => {
            search::biome_center(height, from, biome, pace).map(|at| (at, yaw))
        }
        TeleportTarget::Place(SiteKind::Station) => search::station(height, from, pace),
        TeleportTarget::Place(kind) => search::place_entrance(height, from, kind, None, pace),
        TeleportTarget::Town(kind) => {
            search::place_entrance(height, from, SiteKind::Town, Some(kind), pace)
        }
        TeleportTarget::Sight(sight) => search::town_sight(height, from, sight, pace),
        TeleportTarget::River => search::river_bank(height, from, 0.0, pace),
        TeleportTarget::BigRiver => search::river_bank(height, from, BIG_RIVER_WIDTH, pace),
        TeleportTarget::Pier => search::pier(height, from),
        TeleportTarget::Ships => search::ships(height, from),
        TeleportTarget::Lake => search::lake_shore(height, from, pace),
        TeleportTarget::Railway => search::rail_station(height, from, false, pace),
        TeleportTarget::Junction => search::rail_station(height, from, true, pace),
        TeleportTarget::Climb => search::climb(height, from, pace),
        TeleportTarget::Mud => search::mud(height, from, pace).map(|at| (at, yaw)),
        TeleportTarget::Landmark(kind) => search::landmark(height, from, kind, pace),
        // One look at the roads around, too big to split.
        TeleportTarget::Road => pace.go_on().then(|| search::road(height, from))?,
        TeleportTarget::Ramp => pace.go_on().then(|| search::ramp(height, from))?,
        TeleportTarget::Rest => pace.go_on().then(|| search::rest(height, from))?,
        TeleportTarget::Tunnel => pace.go_on().then(|| search::tunnel(height, from))?,
    }
}

/// The pose of a car dropped at `at`, onto the sea where the ground is under
/// it, or onto the deck of a viaduct over it.
pub(super) fn dropped_at(height: &TerrainHeight, at: Vec2, yaw: f32) -> Transform {
    let ground = height.height(at.x, at.y).max(WATER_LEVEL);
    let deck = (height.biomes.crossing_near(at, 0.0)).and_then(|spires| spires.deck(at));
    let ground = deck.unwrap_or(ground);
    Transform::from_xyz(at.x, ground + DROP, at.y).with_rotation(upright(yaw))
}

/// Keeps a teleported car still at its destination until the chunks
/// around it exist. The terrain streams around the car's `Transform`, so
/// that is moved along with the physics position.
pub(super) fn hold_teleported_car(
    mut hold: ResMut<TeleportHold>,
    (spires, reefs, terrain): (
        Res<crate::spires::SpiresShown>,
        Res<crate::reefs::ReefRocks>,
        Res<Terrain>,
    ),
    chunks: Res<TerrainChunks>,
    mut car: Query<
        (
            &mut Transform,
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        With<Car>,
    >,
) {
    let Some(target) = hold.0 else {
        return;
    };
    let Ok((mut transform, mut position, mut rotation, mut linear, mut angular)) = car.single_mut()
    else {
        return;
    };
    *transform = target;
    position.0 = target.translation;
    rotation.0 = target.rotation;
    linear.0 = Vec3::ZERO;
    angular.0 = Vec3::ZERO;
    if chunks.ready_around(target.translation, crate::terrain::READY_RADIUS)
        && spires.ready_around(target.translation, &terrain)
        && reefs.ready_around(target.translation, &terrain)
    {
        hold.0 = None;
    }
}
