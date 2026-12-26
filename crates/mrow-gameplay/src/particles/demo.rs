//! Shows one effect over and over ahead of the car, for the console's `fx`.

use bevy::prelude::*;

use super::{Particles, Surface, recipes};
use crate::{
    car::Car,
    terrain::{Going, Terrain},
};

/// Seconds an effect is shown for, how far ahead of the car, in metres.
const SHOWN: f32 = 9.0;
const AHEAD: f32 = 16.0;

/// The effects there are to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Show {
    Gun,
    Cannon,
    Rail,
    Arc,
    Explosion,
    Bomblet,
    Shockwave,
    Fire,
    Dirt,
    Wood,
    Stone,
    Splash,
    Waterfall,
    Dust,
    Burnout,
    Spray,
    Engine,
    Rocket,
    Ghost,
}

impl Show {
    const ALL: [(Self, &'static str); 19] = [
        (Self::Gun, "gun"),
        (Self::Cannon, "cannon"),
        (Self::Rail, "rail"),
        (Self::Arc, "arc"),
        (Self::Explosion, "explosion"),
        (Self::Bomblet, "bomblet"),
        (Self::Shockwave, "shockwave"),
        (Self::Fire, "fire"),
        (Self::Dirt, "dirt"),
        (Self::Wood, "wood"),
        (Self::Stone, "stone"),
        (Self::Splash, "splash"),
        (Self::Waterfall, "waterfall"),
        (Self::Dust, "dust"),
        (Self::Burnout, "burnout"),
        (Self::Spray, "spray"),
        (Self::Engine, "engine"),
        (Self::Rocket, "rocket"),
        (Self::Ghost, "ghost"),
    ];

    pub(crate) fn named(name: &str) -> Option<Self> {
        (Self::ALL.iter())
            .find(|(_, id)| *id == name)
            .map(|(show, _)| *show)
    }

    /// Seconds between two of it; none for what goes on and on.
    fn every(self) -> f32 {
        match self {
            Self::Gun | Self::Dirt | Self::Wood | Self::Stone | Self::Fire => 0.11,
            Self::Arc => 0.3,
            Self::Explosion | Self::Shockwave | Self::Splash => 3.0,
            Self::Cannon | Self::Rail | Self::Bomblet => 1.2,
            _ => 0.0,
        }
    }
}

/// What is being shown.
#[derive(Resource, Default)]
pub(crate) struct Demo {
    pub show: Option<Show>,
    shown: f32,
    wait: f32,
}

impl Demo {
    pub(crate) fn start(&mut self, show: Show) {
        *self = Self {
            show: Some(show),
            ..default()
        };
    }
}

pub(super) fn run_demo(
    time: Res<Time>,
    terrain: Res<Terrain>,
    cars: Query<&Transform, With<Car>>,
    mut demo: ResMut<Demo>,
    mut particles: ResMut<Particles>,
) {
    let (Some(show), Ok(car)) = (demo.show, cars.single()) else {
        return;
    };
    let dt = time.delta_secs();
    demo.shown += dt;
    demo.wait -= dt;
    if demo.shown > SHOWN {
        demo.show = None;
        return;
    }
    if demo.wait > 0.0 {
        return;
    }
    demo.wait = show.every();
    let p = &mut *particles;
    let ahead = car.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let side = ahead.cross(Vec3::Y);
    let at = car.translation + ahead * AHEAD;
    let ground = at.with_y(terrain.height.floor(at) + 0.05);
    let held = ground + Vec3::Y * 1.6 - side * 2.0;
    let mut tyres = |going: Going, slip: f32, wet: f32| {
        // A wheel that passes by from left to right.
        let velocity = side * 24.0;
        let along = (demo.shown % 1.6 - 0.8) * 24.0;
        let at = ground + side * along;
        let tyre = recipes::Tyre {
            at: at.with_y(terrain.height.floor(at)),
            normal: Vec3::Y,
            velocity,
            slip,
            going,
            wet,
            in_water: false,
            snow: 0.0,
            dt: dt * 2.0,
        };
        recipes::tyre(p, &tyre);
    };
    let earth = Going {
        loose: 1.0,
        ..default()
    };
    let road = Going {
        paved: 1.0,
        ..default()
    };
    match show {
        Show::Dust => tyres(earth, 2.0, 0.0),
        Show::Burnout => tyres(road, 9.0, 0.0),
        Show::Spray => tyres(road, 0.0, 1.0),
        Show::Gun => recipes::muzzle_flash(p, held, side, 0.5),
        Show::Cannon => {
            recipes::muzzle_flash(p, held, side, 2.2);
            recipes::gun_smoke(p, held, side, 1.8);
        }
        Show::Rail => {
            recipes::rail_flash(p, held, side, 1.0);
            recipes::beam(p, held, held + side * 60.0, 1.0);
        }
        Show::Arc => recipes::arc(p, held, held + side * 5.0 - Vec3::Y),
        Show::Explosion => recipes::explosion(p, ground, Vec3::Y, 3.5),
        Show::Bomblet => recipes::pop(p, ground, 1.8),
        Show::Shockwave => recipes::ring(p, ground, 12.0),
        Show::Fire => recipes::flames(p, ground, 1.6),
        Show::Dirt => recipes::impact(p, ground, Vec3::Y, Surface::Ground, 1.0),
        Show::Wood => recipes::impact(p, held, -ahead, Surface::Wood, 1.0),
        Show::Stone => recipes::impact(p, held, -ahead, Surface::Stone, 1.0),
        Show::Splash => recipes::splash(p, ground, 1.5),
        Show::Waterfall => recipes::waterfall(p, ground, -ahead, 9.0, 45.0, dt),
        Show::Engine => recipes::failing_engine(p, held, Vec3::ZERO, 0.9, dt),
        Show::Rocket => recipes::exhaust(p, held, side, Vec3::ZERO, 0.2, dt),
        Show::Ghost => recipes::wisps(p, held, side * 15.0, Vec3::new(0.3, 0.78, 1.0), dt),
    }
}
