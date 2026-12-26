//! The light fireflies give: a few real lights, shared by the clumps nearest
//! the eye and the gathering, and the glow of the mist about each. Where fog
//! is drawn on the pools (`environment/ground_fog.rs`), they light it up.

use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    camera::GameplayCamera,
    environment::MistLamp,
    particles::{Glint, Look, Particles},
    settings::PlayerSettings,
    tuning::tune,
};

/// Lights for the clumps, and for the gathering.
const CLUMPS: usize = 4;
const GATHERED: usize = 2;
/// How far ahead of the eye the clumps that shine are looked for, how far
/// from there they still do, and over how many metres a light fades as it
/// passes from one clump to the next.
const AHEAD: f32 = 9.0;
const NEAR: f32 = 45.0;
const HANDOVER: f32 = 6.0;
/// Lumens of one firefly at its brightest, and most a clump or the gathering
/// gives, in fireflies.
const LUMENS: f32 = 3.2e5;
const CLUMP_MOST: f32 = 4.0;
const GATHERED_MOST: f32 = 45.0;
/// How brightly the mist glows about each, for every firefly.
const CLUMP_MIST: f32 = 0.007;
const GATHERED_MIST: f32 = 0.002;
/// How far over a clump its light is, in metres.
const LIFT: f32 = 0.8;
/// How far they reach, in metres.
const REACH: f32 = 14.0;
const GATHERED_REACH: f32 = 34.0;
/// From how far off the gathering's lights are worth it.
const GATHERED_SEEN: f32 = 170.0;

/// The light of one swarm: how much, in fireflies, and from where.
#[derive(Clone, Copy, Default)]
pub(super) struct Shine {
    sum: Vec3,
    floor: f32,
    tint: Vec3,
    bright: f32,
}

impl Shine {
    pub(super) fn add(&mut self, at: Vec3, bright: f32, floor: f32, tint: Vec3) {
        self.sum += at * bright;
        self.floor += floor * bright;
        self.tint += tint * bright;
        self.bright += bright;
    }

    fn middle(&self) -> Vec3 {
        self.sum / self.bright.max(1e-6)
    }

    /// Their colours together.
    fn tint(&self) -> Vec3 {
        self.tint / self.bright.max(1e-6)
    }

    /// The glow of the mist about it.
    fn mist(&self, size: f32, glow: f32) -> Glint {
        Glint {
            look: Look::Glint,
            at: self.middle(),
            size,
            tint: self.tint(),
            core: 0.0,
            glow,
            floor: self.floor / self.bright.max(1e-6),
        }
    }
}

/// What each swarm gives this frame.
#[derive(Resource, Default)]
pub(super) struct Shines {
    pub(super) haunts: Vec<Shine>,
    pub(super) gathering: Shine,
}

impl Shines {
    pub(super) fn clear(&mut self) {
        self.haunts.clear();
        self.gathering = Shine::default();
    }
}

#[derive(Component)]
pub(super) struct Lamp(usize);

/// They are there from the start, dark, like those of the particles.
pub(super) fn spawn_lamps(mut commands: Commands) {
    for index in 0..GATHERED + CLUMPS {
        commands.spawn((
            Name::new("Firefly light"),
            Lamp(index),
            PointLight {
                intensity: 0.0,
                range: if index < GATHERED {
                    GATHERED_REACH
                } else {
                    REACH
                },
                ..default()
            },
            MistLamp {
                tint: LinearRgba::BLACK,
                strength: 0.0,
            },
            Visibility::Hidden,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}

pub(super) fn shine(
    mut shines: ResMut<Shines>,
    mut particles: ResMut<Particles>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    settings: Res<PlayerSettings>,
    mut lamps: Query<(
        &Lamp,
        &mut PointLight,
        &mut MistLamp,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    let eye = camera.translation();
    let gain = LUMENS * tune("firefly-light", 1.0);
    // Fog that is drawn shows their light itself.
    let mist = if settings.graphics.fog_banks() {
        0.0
    } else {
        tune("firefly-mist", 1.0)
    };
    let glints = particles.glints();

    let gathering = shines.gathering;
    let strong = gathering.bright.min(GATHERED_MOST);
    if strong * mist > 0.0 {
        glints.push(gathering.mist(17.0, GATHERED_MIST * strong * mist));
    }

    // The nearest shine; each fades before the next takes its light.
    let from = eye + camera.forward().with_y(0.0).normalize_or_zero() * AHEAD;
    let away = |shine: &Shine| shine.middle().distance(from);
    let near = &mut shines.haunts;
    near.retain(|shine| shine.bright > 0.02 && away(shine) < NEAR);
    near.sort_unstable_by(|a, b| away(a).total_cmp(&away(b)));
    let edge = near.get(CLUMPS).map_or(NEAR, away);

    for (lamp, mut light, mut glow, mut place, mut visibility) in &mut lamps {
        let (at, tint, lumens) = if lamp.0 < GATHERED {
            // One low, over the mud, and one high in the swarm.
            let up = if lamp.0 == 0 { -1.2 } else { 2.5 };
            let near = (1.0 - gathering.middle().distance(eye) / GATHERED_SEEN).clamp(0.0, 0.25);
            (
                gathering.middle() + Vec3::Y * up,
                gathering.tint(),
                strong / GATHERED as f32 * near * 4.0,
            )
        } else if let Some(shine) = near.get(lamp.0 - GATHERED) {
            let share = ((edge - away(shine)) / HANDOVER).clamp(0.0, 1.0);
            let strong = shine.bright.min(CLUMP_MOST) * share;
            if mist > 0.0 {
                glints.push(shine.mist(5.0, CLUMP_MIST * strong * mist));
            }
            // Higher than they are, or it would only light a spot.
            (shine.middle() + Vec3::Y * LIFT, shine.tint(), strong)
        } else {
            (Vec3::ZERO, Vec3::ONE, 0.0)
        };
        glow.strength = lumens;
        glow.tint = LinearRgba::rgb(tint.x, tint.y, tint.z);
        let lumens = lumens * gain;
        if lumens <= 0.0 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Visible);
        light.intensity = lumens;
        light.color = Color::linear_rgb(tint.x, tint.y, tint.z);
        place.translation = at;
    }
}
