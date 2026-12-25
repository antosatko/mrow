//! How a helicopter comes once the transmitter (`transmitter.rs`) or the
//! console has called it, as a boss or a friend.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    super::{Caller, Hunter, drone, heading, model},
    AFAR, CRUISE, HEALTH, HIGH, Heli, LAMP, RUNS, SPREAD, Task, fit,
};
use crate::{
    audio::{Movement, Sfx},
    bosses::Plated,
    car::Car,
    enemies::EnemyOrders,
    environment::MistBeam,
    terrain::{Terrain, WATER_LEVEL},
    weapons::{Shootable, ShotRng},
};

#[allow(clippy::too_many_arguments)]
pub(in crate::hunters) fn arrive(
    mut commands: Commands,
    mut orders: ResMut<EnemyOrders>,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    mut rng: ResMut<ShotRng>,
    cars: Query<&Transform, With<Car>>,
    helis: Query<&Heli>,
) {
    let (Ok(car), Some(caller)) = (cars.single(), orders.called.take()) else {
        return;
    };
    if caller == Caller::Boss && helis.iter().any(Heli::boss) {
        return;
    }
    let way = Quat::from_rotation_y(rng.next() * std::f32::consts::TAU) * Vec3::NEG_Z;
    let from = car.translation - way * AFAR;
    let ground = terrain.height.height(from.x, from.z).max(WATER_LEVEL);
    let at = from.with_y(ground.max(car.translation.y) + HIGH);
    let shapes = vec![
        (
            Vec3::new(0.0, 0.1, -0.7),
            Quat::IDENTITY,
            Collider::cuboid(2.1, 2.7, 7.0),
        ),
        (
            Vec3::new(0.0, 0.7, 5.4),
            Quat::IDENTITY,
            Collider::cuboid(0.8, 0.9, 6.0),
        ),
    ];
    info!("A helicopter comes from {from}, as {caller:?}");
    let mut body = commands.spawn((
        Name::new("Helicopter"),
        Heli {
            caller,
            mark: car.translation,
            drive: Vec3::ZERO,
            quarry: None,
            task: Task::Circling,
            at,
            velocity: way * CRUISE,
            pull: Vec3::ZERO,
            heading: heading(way),
            spin: 0.0,
            round: if rng.next() < 0.5 { 1.0 } else { -1.0 },
            clock: 0.0,
            next_run: RUNS * 0.7,
            sees: false,
            look: 0.0,
            aim: default(),
            off: 1.0,
            trigger: 0.0,
            round_due: 0.0,
        },
        super::super::body(
            Movement::Heli,
            at,
            Quat::from_rotation_y(heading(way)),
            shapes,
        ),
    ));
    match caller {
        // Nothing touches it but rounds (`Shootable`), and it stands in nobody's way.
        Caller::Friend => {
            body.insert((
                Hunter {
                    fighting: false,
                    friend: true,
                    music: Movement::Heli,
                },
                CollisionLayers::NONE,
                Shootable {
                    radius: 2.6,
                    taken: 0.0,
                },
            ));
        }
        Caller::Boss => {
            body.insert(Plated { health: HEALTH });
        }
    }
    let light = match caller {
        Caller::Friend => Color::srgb(0.6, 1.0, 0.75),
        Caller::Boss => Color::srgb(1.0, 0.96, 0.86),
    };
    body.with_children(|heli| {
        heli.spawn(model(&server, "hunters/heli.glb")).observe(fit);
        heli.spawn((
            drone(Sfx::Helicopter, 60.0),
            Transform::from_xyz(0.0, 2.0, 0.0),
        ));
        heli.spawn((
            SpotLight {
                color: light,
                intensity: 0.0,
                range: 170.0,
                inner_angle: SPREAD * 0.5,
                outer_angle: SPREAD,
                ..default()
            },
            MistBeam {
                tint: LinearRgba::BLACK,
                spread: SPREAD,
                length: 120.0,
            },
            Transform::from_translation(LAMP),
        ));
    });
}
