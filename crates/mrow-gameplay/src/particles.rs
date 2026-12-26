//! Particles: fire, smoke, dust, sparks, spray and beams, all in one pool
//! that is moved here and drawn at once, sorted by distance
//! (`particles/draw.rs`), and the short lights that go with them. Effects are
//! written where they happen, as bursts (`Burst::burst`).

mod demo;
mod draw;
mod lights;
mod recipes;

use std::{
    f32::consts::TAU,
    sync::atomic::{AtomicU64, Ordering},
};

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{GameplaySet, camera::GameplayCamera, terrain::SplitMix};

pub(crate) use demo::{Demo, Show};
pub(crate) use draw::ParticlesReady;
pub(crate) use recipes::*;

/// Most particles alive at once. What little matters stops coming well
/// before (`Particles::room`).
const MOST: usize = 8192;

/// What a particle looks like; `particles.wesl` has the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Smoke, dust or mist, lit by the sky and the sun.
    Puff = 0,
    /// A whole explosion, from fireball to black smoke.
    Blast = 1,
    /// Burning gas.
    Fire = 2,
    /// A flame standing on what burns, `axis` high.
    Flame = 3,
    /// A glowing streak along its flight.
    Spark = 4,
    /// A flare with rays.
    Flash = 5,
    /// A beam `axis` to either side of its middle.
    Beam = 6,
    /// A ragged ring lying across `axis`.
    Ring = 7,
    /// A cluster of drops, or of crumbs of earth.
    Drops = 8,
    /// Water torn into drops as it flies.
    Spray = 9,
    /// A small steady light and its halo (`Glint`).
    Glint = 10,
    /// A glint mirrored in still water.
    Mirror = 11,
    /// Smoke or mist lit up by a beam in it: it swells and fades.
    Glow = 12,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Particle {
    pub look: Look,
    pub at: Vec3,
    pub velocity: Vec3,
    /// Radius when it appears and at its end, in metres.
    pub size: (f32, f32),
    /// Seconds before it shows, and that it then lasts.
    pub delay: f32,
    pub life: f32,
    pub tint: Vec3,
    pub alpha: f32,
    /// How brightly it glows of itself, 1 being as bright as white paper in
    /// the sun.
    pub glow: f32,
    /// Share of its speed the air takes each second.
    pub drag: f32,
    /// Speed it gains upward each second.
    pub lift: f32,
    /// Turns per second, in radians.
    pub spin: f32,
    /// The way it points, by its look; zero for one that faces the camera.
    pub axis: Vec3,
    /// Height of the ground it bounces off.
    pub floor: f32,
}

impl Particle {
    pub(crate) fn new(look: Look, at: Vec3) -> Self {
        Self {
            look,
            at,
            velocity: Vec3::ZERO,
            size: (0.5, 0.5),
            delay: 0.0,
            life: 1.0,
            tint: Vec3::ONE,
            alpha: 1.0,
            glow: 0.0,
            drag: 0.0,
            lift: 0.0,
            spin: 0.0,
            axis: Vec3::ZERO,
            floor: f32::NEG_INFINITY,
        }
    }
}

/// A small light that lasts, such as a firefly: whoever owns it moves it and
/// lists it anew each frame (`Particles::glints`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Glint {
    /// `Glint` or `Mirror`.
    pub look: Look,
    pub at: Vec3,
    /// Radius of its halo, in metres.
    pub size: f32,
    pub tint: Vec3,
    /// 1 for a light with its halo, 0 for only the glow of the mist about
    /// one, which is as strong as the air is thick.
    pub core: f32,
    pub glow: f32,
    /// Height of the ground, into which that glow fades, or of the water that
    /// mirrors the light.
    pub floor: f32,
}

struct Live {
    particle: Particle,
    age: f32,
    angle: f32,
    /// Picks its variant, 0 to 1.
    seed: f32,
    /// Whether it has been drawn.
    shown: bool,
}

/// Every particle there is.
#[derive(Resource)]
pub(crate) struct Particles {
    live: Vec<Live>,
    flares: Vec<lights::Flare>,
    glints: Vec<Glint>,
    /// Counts the dice thrown. Atomic only so that effects can throw them
    /// while they add a particle.
    dice: AtomicU64,
    /// Where they are seen from.
    eye: Vec3,
}

impl Default for Particles {
    fn default() -> Self {
        Self {
            live: Vec::with_capacity(MOST),
            flares: Vec::new(),
            glints: Vec::new(),
            dice: AtomicU64::new(0),
            eye: Vec3::ZERO,
        }
    }
}

impl Particles {
    pub(crate) fn add(&mut self, particle: Particle) {
        if self.live.len() < MOST {
            let (angle, seed) = (self.unit() * TAU, self.unit());
            self.live.push(Live {
                particle,
                age: -particle.delay,
                angle,
                seed,
                shown: false,
            });
        }
    }

    /// A light at `at` that reaches `reach` metres and dies within `life`.
    pub(crate) fn flare(&mut self, at: Vec3, tint: Vec3, reach: f32, life: f32) {
        self.flares.push(lights::Flare {
            at,
            tint,
            reach,
            life,
            age: 0.0,
        });
    }

    /// The lights that last, drawn as listed until that changes.
    pub(crate) fn glints(&mut self) -> &mut Vec<Glint> {
        &mut self.glints
    }

    /// 0 to 1.
    pub(crate) fn unit(&self) -> f32 {
        let throw = self.dice.fetch_add(1, Ordering::Relaxed);
        SplitMix::from_key(throw.wrapping_mul(0x9E37_79B9_7F4A_7C15)).unit()
    }

    pub(crate) fn between(&self, least: f32, most: f32) -> f32 {
        least + (most - least) * self.unit()
    }

    /// Anywhere in the unit ball.
    pub(crate) fn ball(&self) -> Vec3 {
        let up = self.between(-1.0, 1.0);
        let around = Vec2::from_angle(self.unit() * TAU) * (1.0 - up * up).sqrt();
        Vec3::new(around.x, up, around.y) * self.unit().cbrt()
    }

    /// Any way along the ground.
    pub(crate) fn around(&self) -> Vec3 {
        let way = Vec2::from_angle(self.unit() * TAU);
        Vec3::new(way.x, 0.0, way.y)
    }

    /// `count` as fits how far away `at` is and how full the pool is; a rest
    /// below one is left to chance.
    pub(crate) fn some(&self, at: Vec3, count: f32) -> usize {
        let near = (90.0 / self.eye.distance(at).max(90.0)).max(0.25);
        (count * near * self.room() + self.unit()) as usize
    }

    /// Falls from 1 to 0 as the last half of the pool fills.
    fn room(&self) -> f32 {
        let full = self.live.len() as f32 / MOST as f32;
        (2.0 - 2.0 * full).clamp(0.0, 1.0)
    }

    pub(crate) fn seen_within(&self, at: Vec3, reach: f32) -> bool {
        self.eye.distance_squared(at) < reach * reach
    }
}

/// Effects are asked for through `Commands`, as whatever happens has them.
pub(crate) trait Burst {
    fn burst(&mut self, effect: impl FnOnce(&mut Particles) + Send + 'static);
}

impl Burst for Commands<'_, '_> {
    fn burst(&mut self, effect: impl FnOnce(&mut Particles) + Send + 'static) {
        self.queue(move |world: &mut World| effect(&mut world.resource_mut::<Particles>()));
    }
}

pub(crate) struct ParticlesPlugin;

impl Plugin for ParticlesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(draw::plugin)
            .init_resource::<Particles>()
            .init_resource::<Demo>()
            .add_systems(
                OnEnter(AppState::Loading),
                (draw::spawn_sheet, lights::spawn_lamps),
            )
            .add_systems(OnExit(AppState::InGame), clear)
            .add_systems(
                Update,
                ((demo::run_demo, fly).chain().run_if(running), lights::shine)
                    .chain()
                    .after(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            )
            // Once the camera stands where the frame is seen from.
            .add_systems(
                PostUpdate,
                draw::show
                    .after(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn running(time: Res<Time<Physics>>) -> bool {
    !time.is_paused()
}

fn clear(mut particles: ResMut<Particles>) {
    particles.live.clear();
    particles.flares.clear();
    particles.glints.clear();
}

fn fly(
    time: Res<Time>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut particles: ResMut<Particles>,
) {
    let dt = time.delta_secs();
    if let Ok(camera) = cameras.single() {
        particles.eye = camera.translation();
    }
    particles.live.retain_mut(|live| {
        live.age += dt;
        let particle = &mut live.particle;
        if live.age < 0.0 {
            return true;
        }
        if !live.shown {
            // Drawn once where it starts, so that a flash shorter than a slow
            // frame is seen all the same.
            live.shown = true;
            live.age = 0.0;
            return true;
        }
        particle.velocity *= (-particle.drag * dt).exp();
        particle.velocity.y += particle.lift * dt;
        particle.at += particle.velocity * dt;
        live.angle += particle.spin * dt;
        if particle.at.y < particle.floor && particle.velocity.y < 0.0 {
            particle.at.y = particle.floor;
            particle.velocity *= Vec3::new(0.55, -0.35, 0.55);
        }
        live.age < particle.life
    });
}
