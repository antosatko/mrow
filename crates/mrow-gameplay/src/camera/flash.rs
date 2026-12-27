//! How the picture answers blows to the car, by what struck it: enemy fire
//! lights the side it came from, knocks and falls darken the view for a
//! moment, and explosions flash and drain the colour. `HitFlash` holds how much
//! of each is left; this grades the camera by it, and the HUD draws the rest.

use bevy::{prelude::*, render::view::ColorGrading};

use super::GameplayCamera;
use crate::{
    GameMode, GameplaySet,
    car::{Blow, CarHit, untouchable},
    console::Cheats,
    graphics::colors,
    settings::PlayerSettings,
    swamp::blessing::Blessing,
    utilities::UtilitySlots,
};
use mrow_core::state::AppState;

/// Seconds in which each part falls to about a third.
const SIDE_FADE: f32 = 0.32;
const POP_FADE: f32 = 0.05;
const DIP_FADE: f32 = 0.14;
const DAZE_FADE: f32 = 0.6;
const JOLT_FADE: f32 = 0.14;
/// Least seconds between two bright pops: they must never strobe.
const POP_REST: f32 = 0.45;
/// Damage of a blow that is felt in full, and that is not felt at all.
const FULL: f32 = 25.0;
const LEAST: f32 = 0.5;

/// What is left of the last blows, each from 0 to 1. A new blow raises them
/// and never adds up, so steady fire holds them instead of flickering.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct HitFlash {
    /// Fire from the front, right, rear and left of the view.
    pub sides: [f32; 4],
    /// The bright flash of an explosion.
    pub pop: f32,
    /// The dark moment of a knock.
    pub dip: f32,
    /// Colour drained and the view closed in after an explosion.
    pub daze: f32,
    pub jolt: f32,
}

impl HitFlash {
    /// `way` is where the blow came from in the camera's space.
    fn strike(&mut self, hit: &CarHit, way: Option<Vec3>, may_pop: bool) {
        let power = (hit.damage() / FULL).min(1.0);
        let raise = |part: &mut f32, to: f32| *part = part.max(to);
        raise(&mut self.jolt, 0.3 + 0.7 * power);
        if hit.from == Blow::Enemy || hit.blast {
            let bright = 0.45 + 0.55 * power;
            let way = way.map(|way| way.xz().normalize_or_zero());
            let shares = match way {
                Some(way) if way != Vec2::ZERO => [-way.y, way.x, way.y, -way.x],
                // From nowhere in particular: a little of every side.
                _ => [0.5; 4],
            };
            for (side, share) in self.sides.iter_mut().zip(shares) {
                raise(side, bright * share.max(0.0));
            }
        } else {
            raise(&mut self.dip, 0.2 + 0.7 * power);
        }
        if hit.blast {
            raise(&mut self.daze, 0.45 + 0.4 * power);
            if may_pop {
                raise(&mut self.pop, 0.5 + 0.3 * power);
            }
        }
    }

    fn fade(&mut self, dt: f32) {
        let fall = |part: &mut f32, time: f32| {
            *part *= (-dt / time).exp();
            if *part < 0.01 {
                *part = 0.0;
            }
        };
        for side in &mut self.sides {
            fall(side, SIDE_FADE);
        }
        fall(&mut self.pop, POP_FADE);
        fall(&mut self.dip, DIP_FADE);
        fall(&mut self.daze, DAZE_FADE);
        fall(&mut self.jolt, JOLT_FADE);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<HitFlash>()
        .add_systems(OnEnter(AppState::InGame), clear)
        .add_systems(
            Update,
            feel_hits
                .in_set(GameplaySet::Simulation)
                .run_if(in_state(AppState::InGame)),
        )
        .add_systems(
            PostUpdate,
            grade.run_if(resource_changed::<HitFlash>.or_else(resource_changed::<PlayerSettings>)),
        );
}

fn clear(mut flash: ResMut<HitFlash>) {
    *flash = HitFlash::default();
}

fn feel_hits(
    time: Res<Time>,
    mode: Res<GameMode>,
    (cheats, slots, blessing): (Res<Cheats>, Res<UtilitySlots>, Res<Blessing>),
    mut hits: MessageReader<CarHit>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut rest: Local<f32>,
    mut flash: ResMut<HitFlash>,
) {
    let dt = time.delta_secs();
    *rest -= dt;
    let mut next = flash.clone();
    next.fade(dt);
    // Knocks are felt in every mode, also in those they do not hurt in.
    let safe = mode.takes_damage() && untouchable(&cheats, &slots, &blessing);
    let view = cameras.single().ok();
    for hit in hits.read() {
        if safe || (hit.from == Blow::World && hit.damage() < LEAST) {
            continue;
        }
        let way = (hit.way.zip(view)).map(|(way, view)| flat(view).inverse() * way);
        next.strike(hit, way, *rest <= 0.0);
        if hit.blast && *rest <= 0.0 {
            *rest = POP_REST;
        }
    }
    flash.set_if_neq(next);
}

/// The view's heading without its pitch.
fn flat(view: &GlobalTransform) -> Quat {
    let right = view.right();
    Quat::from_rotation_y((-right.z).atan2(right.x))
}

fn grade(
    flash: Res<HitFlash>,
    settings: Res<PlayerSettings>,
    mut cameras: Query<&mut ColorGrading, With<GameplayCamera>>,
) {
    let strength = settings.hit_flash / 100.0;
    let (pop, daze) = (flash.pop * strength, flash.daze * strength);
    let dip = flash.dip * strength * (1.0 - pop);
    for mut grading in &mut cameras {
        let mut next = colors(&settings.graphics);
        next.global.exposure += (1.0 - 0.45 * dip - 0.2 * daze + 0.7 * pop).log2();
        next.global.post_saturation *= 1.0 - (0.85 * daze + 0.3 * dip).min(1.0);
        *grading = next;
    }
}
