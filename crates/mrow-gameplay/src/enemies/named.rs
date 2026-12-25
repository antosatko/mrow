//! Vrana, the raider who ran the ghost off the road (`swamp/grudge.rs`) and
//! drives with its engine: tougher than others, in a car nobody else has.
//! They hold out at the place the story names, and are there again whenever
//! the player comes back, until they fall.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{Enemy, EnemyRng, EnemyWreck, Mood, Raider, guards, room_for, spawn_raider};
use crate::{
    assets::{model_material, model_mesh, model_paint},
    car::Car,
    swamp::{Grudge, Story},
    terrain::{Site, SiteMap, Terrain, TerrainChunks},
    vehicle::VehicleModel,
};

const MODEL: VehicleModel = VehicleModel::Rally;
const PARTS: &str = "props/ghost-parts.glb";
const ENGINE: usize = 4;
/// How near the car is when they appear, and when they set out after it.
const APPEARS: f32 = 270.0;
const ROUSED: f32 = 125.0;
/// Times the health of others, and how well armed they are at least.
const TOUGH: f32 = 3.0;
const THREAT: usize = 4;

#[derive(Component)]
pub(super) struct Vrana {
    painted: bool,
}

/// Vrana fell, here.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct Fallen(pub Vec3);

/// The site whose region is `region`, near `at`.
fn lair(terrain: &Terrain, region: IVec2, at: Vec2) -> Option<Site> {
    (terrain.height.place_at(at)).filter(|site| SiteMap::region_of(site.center) == region)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn send(
    mut commands: Commands,
    server: Res<AssetServer>,
    story: Res<Story>,
    (terrain, chunks, spatial): (Res<Terrain>, Res<TerrainChunks>, SpatialQuery),
    danger: Res<super::Danger>,
    mut rng: ResMut<EnemyRng>,
    cars: Query<&Transform, With<Car>>,
    mut alive: Query<(&mut Enemy, &Transform), (With<Vrana>, Without<Car>)>,
    mut wait: Local<f32>,
    time: Res<Time>,
) {
    let (Ok(car), Some(errand)) = (cars.single(), &story.errand) else {
        return;
    };
    let Grudge::Hunted { region, at } = errand.grudge else {
        return;
    };
    let here = car.translation;
    for (mut enemy, place) in &mut alive {
        if enemy.mood == Mood::Watching && (enemy.hurt || place.translation.distance(here) < ROUSED)
        {
            enemy.mood = Mood::Hunting;
        }
    }
    *wait -= time.delta_secs();
    let away = at.distance(here.xz());
    if !alive.is_empty() || *wait > 0.0 || away > APPEARS {
        return;
    }
    *wait = 0.5;
    let hidden = |spot: Vec2| spot.distance(here.xz()) > 40.0;
    let found = lair(&terrain, region, at)
        .and_then(|site| {
            guards::place_for(&terrain, &chunks, &spatial, &site, &mut rng, MODEL, hidden)
        })
        .or_else(|| {
            let turn = rng.next() * std::f32::consts::TAU;
            let near = at + Vec2::from_angle(turn) * (10.0 + 45.0 * rng.next());
            let fits = hidden(near).then(|| room_for(&terrain, &chunks, MODEL, near));
            Some((fits.flatten()?, turn))
        });
    let Some((spot, yaw)) = found else {
        return;
    };
    let raider = Raider {
        model: MODEL,
        at: spot,
        yaw,
        home: None,
    };
    let threat = danger.threat().max(THREAT);
    let body = spawn_raider(&mut commands, &mut rng, threat, raider);
    commands
        .entity(body)
        .insert((Name::new("Vrana"), Vrana { painted: false }));
    commands
        .entity(body)
        .entry::<Enemy>()
        .and_modify(|mut enemy| {
            enemy.health *= TOUGH;
            enemy.mood = Mood::Watching;
        });
    // The engine is too big for the car: it stands through the bonnet.
    let hood = MODEL.spec().hood_mount;
    commands.spawn((
        Mesh3d(model_mesh(&server, PARTS, ENGINE)),
        MeshMaterial3d(model_material(&server, PARTS)),
        Transform::from_translation(hood - Vec3::Y * 0.12),
        ChildOf(body),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.45, 0.78, 1.0),
            intensity: 2.0e5,
            range: 14.0,
            ..default()
        },
        Transform::from_translation(hood + Vec3::Y * 0.9),
        ChildOf(body),
    ));
    info!("Vrana is at {spot:?}");
}

/// Paints the car black, once its model hangs on it.
pub(super) fn paint(
    server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cars: Query<(&mut Vrana, &Children)>,
    mut parts: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    for (mut vrana, children) in &mut cars {
        if vrana.painted {
            continue;
        }
        let plain = model_paint(&server, &format!("vehicles/{}.glb", MODEL.key()), 1);
        let Some(look) = materials.get(&plain).cloned() else {
            continue;
        };
        for child in children.iter() {
            if let Ok(mut part) = parts.get_mut(child)
                && part.0.id() == plain.id()
            {
                part.0 = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.12, 0.11, 0.13),
                    perceptual_roughness: 0.35,
                    ..look.clone()
                });
                vrana.painted = true;
            }
        }
    }
}

pub(super) fn fall(
    fallen: Query<&Position, (With<Vrana>, Added<EnemyWreck>)>,
    mut told: MessageWriter<Fallen>,
) {
    told.write_batch(fallen.iter().map(|at| Fallen(at.0)));
}
