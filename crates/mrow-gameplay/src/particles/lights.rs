//! The short lights of shots and explosions: the strongest few shine on the
//! land through real lights, and on the particles through their shader.

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::Particles;
use crate::tuning::tune;

/// Most that shine at once; `particles.wesl` has the same number.
pub(super) const LAMPS: usize = 8;
/// Lumens of a light that reaches one metre.
const LUMENS: f32 = 6.0e4;

pub(super) struct Flare {
    pub at: Vec3,
    pub tint: Vec3,
    pub reach: f32,
    pub life: f32,
    pub age: f32,
}

impl Flare {
    /// How much of it is left, 1 to 0.
    pub(super) fn left(&self) -> f32 {
        let left = 1.0 - self.age / self.life;
        left * left
    }
}

#[derive(Component)]
pub(super) struct Lamp(usize);

/// They are there from the start, dark, as lights that come and go would be
/// sorted anew each time.
pub(super) fn spawn_lamps(mut commands: Commands) {
    for index in 0..LAMPS {
        commands.spawn((
            Name::new("Flare"),
            Lamp(index),
            PointLight {
                intensity: 0.0,
                ..default()
            },
            Visibility::Hidden,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}

pub(super) fn shine(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    mut particles: ResMut<Particles>,
    mut lamps: Query<(&Lamp, &mut PointLight, &mut Transform, &mut Visibility)>,
) {
    if physics.is_paused()
        || (particles.flares.is_empty() && lamps.iter().all(|lamp| lamp.1.intensity == 0.0))
    {
        return;
    }
    let dt = time.delta_secs();
    let eye = particles.eye;
    let flares = &mut particles.flares;
    // Drawn once at full strength before it fades, however short.
    flares.retain(|flare| flare.age < flare.life);
    let weight = |flare: &Flare| flare.reach * flare.left() / (30.0 + flare.at.distance(eye));
    flares.sort_by(|a, b| weight(b).total_cmp(&weight(a)));
    let gain = LUMENS * tune("flares", 1.0);
    for (lamp, mut light, mut place, mut visibility) in &mut lamps {
        let Some(flare) = flares.get(lamp.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            if light.intensity != 0.0 {
                light.intensity = 0.0;
            }
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        light.intensity = gain * flare.reach * flare.reach * flare.left();
        light.range = flare.reach;
        light.color = Color::linear_rgb(flare.tint.x, flare.tint.y, flare.tint.z);
        place.translation = flare.at;
    }
    for flare in flares {
        flare.age += dt;
    }
}
