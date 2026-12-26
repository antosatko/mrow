//! Auto aim for whoever drives with a steering wheel in a mode with guns:
//! both hands are on the rim, so the gun turns to the nearest enemy in sight
//! by itself. The player still fires.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Loadout, TurretKind, WeaponControls};
use crate::{
    bosses::{BossFight, Plated, Truce},
    car::Car,
    controls::ActionInput,
    enemies::Enemy,
    hunters::{Hunter, Smoke, hides},
    layers::GameLayer,
    places::StationClock,
    settings::PlayerSettings,
};

/// The farthest an enemy is aimed at, in metres.
const REACH: f32 = 250.0;
/// Multiplier on the distance of the one aimed at now, so the gun does not
/// swing to and fro between two.
const KEEP: f32 = 0.7;
/// Seconds between looks for a nearer or a visible one.
const LOOK_EVERY: f32 = 0.2;
/// How high above the car's middle the gun looks from, in metres.
const GUN: f32 = 1.4;
/// Something this near (m) to an enemy's middle is part of it: colliders of
/// the big ones reach far out.
const PART: f32 = 4.0;

/// The enemy the gun is on.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(super) struct AutoAim {
    pub target: Option<Entity>,
    look: f32,
}

type Foe = (
    Entity,
    &'static GlobalTransform,
    Option<&'static LinearVelocity>,
    Has<Enemy>,
    Has<Hunter>,
);
type IsFoe = Or<(
    With<Enemy>,
    (With<Plated>, Without<StationClock>, Without<Truce>),
)>;

pub(super) fn auto_aim(
    time: Res<Time>,
    input: ActionInput,
    settings: Res<PlayerSettings>,
    loadout: Res<Loadout>,
    fight: Res<BossFight>,
    cars: Query<&GlobalTransform, With<Car>>,
    foes: Query<Foe, IsFoe>,
    bodies: Query<&ColliderOf>,
    spatial: SpatialQuery,
    smoke: Query<&Smoke>,
    mut controls: ResMut<WeaponControls>,
    mut auto: ResMut<AutoAim>,
) {
    // No aim means a window is open.
    let on = settings.auto_aim && input.at_wheel() && controls.aim.is_some();
    let Some(car) = cars.single().ok().filter(|_| on) else {
        if auto.target.is_some() {
            *auto = AutoAim::default();
        }
        return;
    };
    let kind = loadout.gun.kind;
    let from = car.translation() + Vec3::Y * GUN;
    let gone = auto.target.is_some_and(|target| !foes.contains(target));
    auto.look -= time.delta_secs();
    if auto.look <= 0.0 || gone {
        auto.look = LOOK_EVERY;
        let reach = kind.range().min(REACH);
        let mut near: Vec<_> = (foes.iter())
            // Ships and wagons only count while their fight is on.
            .filter(|(.., enemy, hunter)| *enemy || *hunter || fight.0.is_some())
            .map(|(foe, place, ..)| (foe, place.translation()))
            .map(|(foe, place)| (from.distance(place), foe, place))
            .filter(|(distance, ..)| *distance < reach)
            .map(|(distance, foe, place)| {
                let keep = if auto.target == Some(foe) { KEEP } else { 1.0 };
                (distance * keep, foe, place)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The mortar shoots over what is in the way.
        auto.target = (near.into_iter())
            .find(|(_, foe, place)| {
                kind == TurretKind::Mortar
                    || (in_sight(&spatial, &bodies, from, *foe, *place)
                        && !hides(&smoke, from, *place))
            })
            .map(|(_, foe, _)| foe);
    }
    let Some((_, place, velocity, ..)) = auto.target.and_then(|target| foes.get(target).ok())
    else {
        return;
    };
    let place = place.translation();
    let speed = kind.spec().muzzle_speed;
    let lead = match velocity {
        Some(velocity) if speed > 0.0 && kind != TurretKind::Mortar => {
            velocity.0 * (from.distance(place) / speed)
        }
        _ => Vec3::ZERO,
    };
    controls.aim = Some(place + lead);
}

/// Whether nothing stands between `from` and the foe at `place`.
fn in_sight(
    spatial: &SpatialQuery,
    bodies: &Query<&ColliderOf>,
    from: Vec3,
    foe: Entity,
    place: Vec3,
) -> bool {
    let Ok(way) = Dir3::new(place - from) else {
        return true;
    };
    let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop]);
    let distance = from.distance(place);
    let hit = spatial.cast_ray(from, way, distance, true, &filter);
    hit.is_none_or(|hit| {
        let body = bodies.get(hit.entity).map_or(hit.entity, |of| of.body);
        body == foe || distance - hit.distance < PART
    })
}
