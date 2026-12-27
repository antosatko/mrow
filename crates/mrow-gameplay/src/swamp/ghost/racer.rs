//! The ghost as a driver in a race (`race/duel.rs`): it goes where it is
//! told, over land and water, whole and with nothing to say.

use super::*;
use look::SpectreAssets;

/// Farther than this from where it should be, it is put there.
const ASTRAY: f32 = 25.0;

/// Where the ghost is to be and how fast it goes there, while it races.
#[derive(Resource, Debug, Default)]
pub(crate) struct GhostRun(pub Option<(Vec2, Vec2)>);

pub(in crate::swamp) fn race(
    mut commands: Commands,
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    run: Res<GhostRun>,
    terrain: Res<Terrain>,
    mut assets: SpectreAssets,
    mut ghosts: Query<(
        Entity,
        &mut Ghost,
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut AngularVelocity,
        &mut GhostMotor,
    )>,
) {
    let dt = time.delta_secs();
    if physics.is_paused() || dt <= 0.0 {
        return;
    }
    let Some((wanted, pace)) = run.0 else {
        for (entity, ..) in &ghosts {
            commands.entity(entity).try_despawn();
        }
        return;
    };
    let height = &terrain.height;
    let Ok((_, mut ghost, mut position, mut rotation, mut velocity, mut spin, mut motor)) =
        ghosts.single_mut()
    else {
        assets.summon(&mut commands, height, (wanted, wanted + pace), Mood::Racing);
        return;
    };
    let ghost = &mut *ghost;
    ghost.clock += dt;
    let off = wanted - ghost.at.xz();
    if off.length() > ASTRAY {
        ghost.at = wanted.extend(surface(height, wanted) + 1.0).xzy();
        ghost.velocity = Vec2::ZERO;
    }
    let faster = pace.length() > ghost.velocity.length() + 0.5;
    ghost.velocity = pace + off.clamp_length_max(6.0) * 1.5;
    if pace.length_squared() > 1.0e-6 {
        let turn = crate::hunters::short((-pace.x).atan2(-pace.y) - ghost.yaw);
        ghost.yaw += turn * (4.5 * dt).min(1.0);
    }
    *motor = GhostMotor {
        speed: (pace.length() / 32.0).min(1.0),
        throttle: if faster { 1.0 } else { 0.35 },
        wear: 0.15,
        running: true,
    };
    let at = ghost.at.xz() + ghost.velocity * dt;
    let ground = surface(height, at) + RADIUS + HANGS + FLOATS;
    let up = (ghost.at.y + (ground - ghost.at.y) * (9.0 * dt).min(1.0)).max(ground - 0.3);
    ghost.at = Vec3::new(at.x, up, at.y);
    let bob = 0.05 * (ghost.clock * 1.7).sin();
    let turned =
        Quat::from_rotation_y(ghost.yaw) * Quat::from_rotation_z(0.03 * (ghost.clock * 1.1).sin());
    shove(
        (ghost.at + Vec3::Y * bob, turned),
        dt,
        &mut position,
        &mut rotation,
        &mut velocity,
        &mut spin,
    );
}
