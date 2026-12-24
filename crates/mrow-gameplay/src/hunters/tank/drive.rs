//! How the tank drives: its tracks and wheels on the ground, the trees it
//! runs down, and its body.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{PROWL, Tank};
use crate::{
    hunters::{short, tracks},
    layers::GameLayer,
    railways::shove,
    terrain::{StandingProp, Terrain, sturdy, topple},
};

/// How it gains speed (m/s²), and how fast it turns (radians/s).
const GAIN: f32 = 2.2;
const SWING: f32 = 0.6;
/// How far its road wheels rise and fall.
const TRAVEL: f32 = 0.16;

/// Drives it on over the ground, each road wheel on what is under it, and
/// knocks down what stands in its way.
#[allow(clippy::type_complexity)]
pub(in crate::hunters) fn drive(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    terrain: Res<Terrain>,
    spatial: SpatialQuery,
    colliders: Query<&ColliderOf>,
    props: Query<(&StandingProp, &GlobalTransform)>,
    mut tanks: Query<&mut Tank>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    let ground = SpatialQueryFilter::from_mask(GameLayer::Ground);
    let standing = SpatialQueryFilter::from_mask(GameLayer::Prop);
    for mut tank in &mut tanks {
        let off = short(tank.course - tank.heading);
        let (speed, turning) = if tank.broken.is_some() {
            (0.0, 0.0)
        } else if tank.backing > 0.0 {
            (-PROWL * 0.6, 0.2)
        } else {
            // It turns where it stands when it must turn far.
            let share = (1.0 - off.abs() / 0.9).clamp(0.0, 1.0);
            let turning = if tank.wanted > 0.0 { off * 1.6 } else { 0.0 };
            (tank.wanted * share, turning.clamp(-SWING, SWING))
        };
        let gain = GAIN * dt;
        tank.speed += (speed - tank.speed).clamp(-2.0 * gain, gain);
        tank.turning += (turning - tank.turning).clamp(-gain, gain);
        tank.heading = short(tank.heading + tank.turning * dt);
        let flat = Quat::from_rotation_y(tank.heading);
        let ahead = flat * Vec3::NEG_Z;
        let step = ahead * tank.speed * dt;
        tank.at += step;
        let (speed, turning) = (tank.speed, tank.turning);
        for (side, x) in [-tracks::TRACK, tracks::TRACK].into_iter().enumerate() {
            // The outer track of a turn runs farther.
            tank.run[side] += (speed + turning * x) * dt;
        }

        // The ground under every wheel, and the plane that fits it best.
        let mut heights = [[0.0; 5]; 2];
        let (mut middle, mut rise, mut spread) = (0.0, 0.0, 0.0);
        for (side, x) in [-tracks::TRACK, tracks::TRACK].into_iter().enumerate() {
            for (i, along) in tracks::WHEELS.into_iter().enumerate() {
                let over = tank.at + flat * Vec3::new(x, 2.2, -along);
                let hit = spatial.cast_ray(over, Dir3::NEG_Y, 7.0, true, &ground);
                let high = hit.map_or_else(
                    || terrain.height.height(over.x, over.z),
                    |hit| over.y - hit.distance,
                );
                heights[side][i] = high;
                middle += high / 10.0;
                rise += high * along;
                spread += along * along;
            }
        }
        let climb = rise / spread;
        let level = |side: usize| heights[side].iter().sum::<f32>() / 5.0;
        let lean = (level(1) - level(0)) / (2.0 * tracks::TRACK);
        let up = (flat * Vec3::new(-lean, 1.0, climb)).normalize_or(Vec3::Y);
        let ease = 1.0 - (-7.0 * dt).exp();
        tank.up = tank.up.lerp(up, ease).normalize_or(Vec3::Y);
        tank.at.y += (middle - tank.at.y) * (1.0 - (-14.0 * dt).exp());
        for side in 0..2 {
            for (i, along) in tracks::WHEELS.into_iter().enumerate() {
                let x = if side == 0 { -1.0 } else { 1.0 } * tracks::TRACK;
                let plane = middle + climb * along + lean * x;
                let lift = (heights[side][i] - plane).clamp(-TRAVEL, TRAVEL);
                let now = tank.lift[side][i];
                tank.lift[side][i] = now + (lift - now) * ease;
            }
        }
        let turned = Quat::from_rotation_arc(Vec3::Y, tank.up) * flat;
        tank.turned = turned;

        if speed.abs() < 0.4 {
            continue;
        }
        let shape = Collider::cuboid(2.9, 1.4, 6.2);
        let at = tank.at + Vec3::Y * 1.2 + ahead * 0.3 * speed.signum();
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
pub(in crate::hunters) fn place(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut tanks: Query<(
        &Tank,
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
    for (tank, mut position, mut rotation, mut velocity, mut spin) in &mut tanks {
        shove(
            (tank.at, tank.turned),
            dt,
            &mut position,
            &mut rotation,
            &mut velocity,
            &mut spin,
        );
    }
}
