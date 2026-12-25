//! Fireflies over the swamps by night: how each one drifts, blinks and keeps
//! clear of the car, and how they are drawn, as glints of the particle sheet.
//! Those that live there are in `fireflies/haunts.rs`, the swarm that now and
//! then draws together over one spot in `fireflies/gathering.rs`, how that
//! scatters in `fireflies/parting.rs`, and the few real lights they share in
//! `fireflies/lights.rs`.

mod gathering;
mod haunts;
mod lights;
mod parting;

use avian3d::prelude::{LinearVelocity, Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    camera::GameplayCamera,
    car::Car,
    mode::with_enemies,
    particles::{Glint, Look, Particles},
    terrain::{SplitMix, smoothstep},
    tuning::tune,
    weather::Weather,
};

pub use gathering::Gathering;
use haunts::Haunts;
use lights::Shine;
use parting::Parting;

/// How dark it is, as `Day::night`, when the first come out and when all are.
const DUSK: (f32, f32) = (0.5, 0.95);
/// Share of them that rain keeps under the leaves.
const RAINED_OFF: f32 = 0.85;
/// Metres from the eye where they start to fade, and are gone.
const SEEN: (f32, f32) = (90.0, 120.0);
/// How strongly they are drawn back to their way, and slowed, per second.
const PULL: f32 = 0.7;
const SLOWED: f32 = 1.5;
/// How near the car they let its path come, standing and per m/s, and at
/// most, in metres.
const CLEAR: f32 = 4.5;
const CLEAR_BY_SPEED: f32 = 0.12;
const CLEAR_MOST: f32 = 8.0;
/// Seconds ahead they see it come.
const FORESEEN: f32 = 0.8;
/// No nearer than this to its middle, whatever happens.
const SHELL: f32 = 2.9;
/// Fastest they flee, in m/s.
const FLIGHT: f32 = 9.0;
/// Radius of one with its halo, and how brightly it glows.
const SIZE: f32 = 0.34;
const GLOW: f32 = 3.4;
/// How far from the eye their mirror images are drawn, in metres, and how
/// bright those are as a share of the light.
const MIRRORED: f32 = 70.0;
const MIRROR: f32 = 0.27;
/// Their light: most are amber, many some shade of green, and a few pale blue
/// or silver.
const AMBER: Vec3 = Vec3::new(1.0, 0.62, 0.16);
const LIME: Vec3 = Vec3::new(0.70, 0.95, 0.20);
const GREEN: Vec3 = Vec3::new(0.22, 0.95, 0.42);
const BLUE: Vec3 = Vec3::new(0.32, 0.72, 1.0);
const SILVER: Vec3 = Vec3::new(0.78, 0.86, 0.95);
const BLUES: f32 = 0.07;
const SILVERS: f32 = 0.03;

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Haunts>()
        .init_resource::<Gathering>()
        .init_resource::<lights::Shines>()
        .add_systems(
            OnEnter(AppState::Loading),
            (haunts::reset, gathering::reset, lights::spawn_lamps),
        )
        .add_systems(
            Update,
            (
                haunts::settle,
                gathering::gather.run_if(with_enemies),
                fly,
                lights::shine,
            )
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(in_state(AppState::InGame).and_then(running)),
        );
}

fn running(time: Res<Time<Physics>>) -> bool {
    !time.is_paused()
}

/// How many are out, 0 to 1.
fn abroad(weather: &Weather) -> f32 {
    smoothstep(DUSK.0, DUSK.1, weather.day().night) * (1.0 - RAINED_OFF * weather.look().rain)
}

/// The light of one firefly, where `green` of them are.
fn tint(green: f32, rng: &mut SplitMix) -> Vec3 {
    let (pick, shade) = (rng.unit(), rng.unit());
    if pick < SILVERS {
        SILVER
    } else if pick < SILVERS + BLUES {
        BLUE.lerp(SILVER, shade * 0.4)
    } else if rng.unit() < green {
        LIME.lerp(GREEN, shade)
    } else {
        AMBER.lerp(LIME, shade * shade * 0.5)
    }
}

/// One firefly. Places are relative to its swarm's anchor.
struct Fly {
    /// The middle of its wandering.
    home: Vec3,
    /// The lowest it flies.
    floor: f32,
    /// Radians per second it circles the anchor.
    turn: f32,
    /// How often per second it sets out from its home for the anchor; zero
    /// for one that stays.
    drawn: f32,
    tint: Vec3,
    /// Sets it apart from others, 0 to 1.
    seed: f32,
    /// The share of fireflies abroad from which it comes out too.
    shy: f32,
    /// Seconds from one flash to the next, and where in that it starts.
    period: f32,
    phase: f32,
    at: Vec3,
    velocity: Vec3,
    /// Whether it has been placed yet.
    placed: bool,
}

impl Fly {
    fn new(home: Vec3, floor: f32, green: f32, rng: &mut SplitMix) -> Self {
        Self {
            home,
            floor,
            turn: 0.0,
            drawn: 0.0,
            tint: tint(green, rng),
            seed: rng.unit(),
            shy: rng.unit() * 0.8,
            period: 2.4 + 2.4 * rng.unit(),
            phase: rng.unit(),
            at: home,
            velocity: Vec3::ZERO,
            placed: false,
        }
    }

    /// Where it wants to be, and how much of it shows on the way there. One
    /// that has only half come out is still far from the anchor if `closing`.
    fn goal(&self, now: f32, out: f32, closing: bool) -> (Vec3, f32) {
        let (a, b) = (self.seed * 40.0, self.seed * 97.0);
        let wander = Vec3::new(
            (now * 0.31 + a).sin() + 0.5 * (now * 0.73 + b).sin(),
            0.45 * (now * 0.47 + b).sin() + 0.2 * (now * 1.1 + a).sin(),
            (now * 0.27 + b).cos() + 0.5 * (now * 0.67 + a).cos(),
        );
        let mut home = self.home;
        let mut shown = 1.0;
        if self.drawn > 0.0 {
            let way = (now * self.drawn + self.phase).fract();
            let near = home.normalize_or_zero().with_y(0.0) * 3.0 + Vec3::Y * 3.0;
            home = home.lerp(near, way * way * (3.0 - 2.0 * way));
            shown = smoothstep(0.0, 0.12, way) * smoothstep(1.0, 0.9, way);
        }
        if closing {
            home *= Vec3::new(1.0, 0.6, 1.0).lerp(Vec3::ONE, out) * (4.0 - 3.0 * out);
        }
        let turned = Quat::from_rotation_y((now * self.turn) % std::f32::consts::TAU) * home;
        (turned + wander, shown)
    }

    /// How brightly it glows just now: a flash that swells quickly, dies
    /// away slowly, and leaves an ember.
    fn flash(&self, now: f32) -> f32 {
        let at = (now / self.period + self.phase).fract();
        0.07 + 0.93 * smoothstep(0.0, 0.14, at) * (1.0 - smoothstep(0.2, 0.7, at))
    }
}

/// Fireflies about one place. All they do is relative to the anchor, so one
/// that moves takes them along.
struct Swarm {
    anchor: Vec3,
    /// Height of the water about it.
    surface: f32,
    flies: Vec<Fly>,
    /// Whether they come from all around as they come out.
    closing: bool,
    /// They scatter for good.
    parting: Option<Parting>,
}

/// The car, as fireflies see it.
#[derive(Clone, Copy)]
struct Threat {
    at: Vec3,
    velocity: Vec3,
}

impl Threat {
    /// How fast a firefly at `at` is driven off, per second.
    fn push(&self, at: Vec3) -> Vec3 {
        let way = self.velocity * FORESEEN;
        let along = (at - self.at).dot(way) / way.length_squared().max(1e-4);
        let away = at - (self.at + way * along.clamp(0.0, 1.0));
        let speed = self.velocity.length();
        let clear = (CLEAR + CLEAR_BY_SPEED * speed).min(CLEAR_MOST);
        let near = 1.0 - away.length() / clear;
        if near <= 0.0 {
            return Vec3::ZERO;
        }
        let out = (away.normalize_or(Vec3::Y) + Vec3::Y * 0.35).normalize();
        out * near * (12.0 + 3.0 * speed)
    }
}

impl Swarm {
    /// Moves them on by `dt` and adds what shows of them to `glints`, where
    /// `share` of them are out. Returns the light they give together.
    fn fly(
        &mut self,
        (now, dt): (f32, f32),
        share: f32,
        car: Option<Threat>,
        eye: Vec3,
        seen: impl Fn(Vec3) -> f32,
        glints: &mut Vec<Glint>,
    ) -> Shine {
        let mut shine = Shine::default();
        if let Some(parting) = &mut self.parting {
            parting.clock += dt;
        }
        let share = self.parting.as_ref().map_or(share, |parting| parting.share);
        for fly in &mut self.flies {
            let out = smoothstep(fly.shy, fly.shy + 0.2, share);
            if out <= 0.0 {
                fly.placed = false;
                continue;
            }
            let (mut goal, mut shown) = fly.goal(now, out, self.closing);
            if let Some(parting) = &self.parting {
                goal += parting.flight(fly.home, fly.seed);
                shown *= parting.left(fly.seed);
            }
            // One that has just set out anew starts from its home.
            if !fly.placed || (shown <= 0.01 && self.parting.is_none()) {
                (fly.at, fly.velocity, fly.placed) = (goal, Vec3::ZERO, true);
            }
            let mut gain = (goal - fly.at) * PULL - fly.velocity * SLOWED;
            if let Some(car) = car {
                gain += car.push(self.anchor + fly.at);
            }
            fly.velocity = (fly.velocity + gain * dt).clamp_length_max(FLIGHT);
            fly.at += fly.velocity * dt;
            if let Some(car) = car {
                let off = self.anchor + fly.at - car.at;
                if off.length_squared() < SHELL * SHELL {
                    fly.at = car.at + off.normalize_or(Vec3::Y) * SHELL - self.anchor;
                }
            }
            fly.at.y = fly.at.y.max(fly.floor);
            let at = self.anchor + fly.at;
            let bright = fly.flash(now) * out * shown * seen(at);
            if bright < 0.004 {
                continue;
            }
            // Its ember and the others' flashes keep the light from flickering.
            let steady = 0.35 * out * shown * seen(at);
            shine.add(at, bright + steady, self.anchor.y + fly.floor, fly.tint);
            let mirrored = MIRROR
                * tune("firefly-mirror", 1.0)
                * smoothstep(MIRRORED, MIRRORED * 0.4, at.distance(eye));
            if mirrored * bright > 0.004 {
                glints.push(Glint {
                    look: Look::Mirror,
                    at,
                    size: SIZE,
                    tint: fly.tint,
                    core: 1.0,
                    glow: GLOW * bright * mirrored,
                    floor: self.surface,
                });
            }
            glints.push(Glint {
                look: Look::Glint,
                at,
                size: SIZE,
                tint: fly.tint,
                core: 1.0,
                glow: GLOW * bright,
                floor: 0.0,
            });
        }
        shine
    }
}

/// Moves all there are and hands them to the particle sheet.
fn fly(
    time: Res<Time>,
    weather: Res<Weather>,
    mut haunts: ResMut<Haunts>,
    mut gathering: ResMut<Gathering>,
    mut particles: ResMut<Particles>,
    mut shines: ResMut<lights::Shines>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut clock: Local<f32>,
) {
    // Long frames would throw them about.
    let dt = time.delta_secs().min(0.05);
    *clock += dt;
    let glints = particles.glints();
    glints.clear();
    shines.clear();
    let Ok(camera) = cameras.single() else {
        return;
    };
    let eye = camera.translation();
    let car = cars.single().ok().map(|(place, velocity)| Threat {
        at: place.translation,
        velocity: velocity.0,
    });
    let step = (*clock, dt);
    let most = tune("fireflies", 1.0).clamp(0.0, 1.0);
    let share = abroad(&weather) * most;
    let seen = |at: Vec3| smoothstep(SEEN.1, SEEN.0, at.distance(eye));
    for swarm in haunts.swarms() {
        let shine = swarm.fly(step, share, car, eye, seen, glints);
        shines.haunts.push(shine);
    }
    let share = gathering.drawn() * most;
    if let Some(swarm) = gathering.swarm() {
        // Seen from as far as the air lets them.
        shines.gathering = swarm.fly(step, share, car, eye, |_| 1.0, glints);
    }
}
