//! The ghost's grudge: finds the place where the raider who has its engine
//! holds out, leads the player there, and has the engine lie where they fell.
//! The raider is `enemies/named.rs`'s.

use std::cell::Cell;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use super::{
    Event,
    story::{Grudge, Story},
};
use crate::{
    assets::{model_material, model_mesh},
    audio::{Sfx, SoundCue},
    car::Car,
    enemies::Fallen,
    navigation::{Goal, Guide, Navigation},
    notifications::GameNotice,
    particles::Burst as _,
    terrain::{SiteKind, Terrain, TerrainHeight},
};

const PARTS: &str = "props/ghost-parts.glb";
const ENGINE: usize = 4;
/// How far from the ghost the raider holds out at least, in metres.
const FAR: f32 = 700.0;
/// How near the car takes the engine.
const REACH: f32 = 5.0;

/// A place, where it is, and the way there.
type Found = Option<(IVec2, Vec2, Vec<Vec3>)>;

/// The search for the raider's place.
#[derive(Resource, Default)]
pub(super) struct Lair(Option<Task<Found>>);

pub(super) fn reset(mut lair: ResMut<Lair>) {
    *lair = default();
}

/// The engine on the ground.
#[derive(Component)]
pub(super) struct Engine;

fn find(height: &TerrainHeight, from: Vec2, spot: Vec2) -> Found {
    // A lonely place before a town, and any before none.
    let lonely = |kind| {
        matches!(
            kind,
            SiteKind::Farm | SiteKind::GasStation | SiteKind::Warehouse
        )
    };
    [true, false].into_iter().find_map(|choosy| {
        let goal = Cell::new(None);
        let way = height.roads.way(
            from,
            false,
            |region, site| {
                let fits = site.kind != SiteKind::Station
                    && (lonely(site.kind) || !choosy)
                    && site.shop.distance(spot) > FAR;
                if fits {
                    goal.set(Some((region, site.shop)));
                }
                fits
            },
            height,
        )?;
        let (region, at) = goal.get()?;
        Some((region, at, way))
    })
}

/// Looks for the raider's place and leads there, once the ghost has told all
/// of it: a way that shows up before that means nothing to the player.
#[allow(clippy::too_many_arguments)]
pub(super) fn seek(
    terrain: Res<Terrain>,
    event: Res<Event>,
    cars: Query<&Transform, With<Car>>,
    mut story: ResMut<Story>,
    mut lair: ResMut<Lair>,
    mut navigation: ResMut<Navigation>,
    mut guide: ResMut<Guide>,
    mut notices: MessageWriter<GameNotice>,
) {
    let (Ok(car), Some(errand)) = (cars.single(), &story.errand) else {
        lair.0 = None;
        return;
    };
    if errand.grudge != Grudge::Told || event.talk.line().is_some() {
        return;
    }
    let (from, spot) = (car.translation.xz(), errand.spot.xz());
    let task = lair.0.get_or_insert_with(|| {
        let height = terrain.height.clone();
        AsyncComputeTaskPool::get().spawn(async move { find(&height, from, spot) })
    });
    let Some(found) = block_on(poll_once(task)) else {
        return;
    };
    lair.0 = None;
    // Where no road leads anywhere, they wait out in the open.
    let (region, at, way) =
        found.unwrap_or_else(|| (IVec2::MAX, spot + Vec2::new(FAR, 0.0), Vec::new()));
    info!("Vrana holds out at {at:?}");
    if let Some(errand) = &mut story.errand {
        errand.grudge = Grudge::Hunted { region, at };
    }
    notices.write(GameNotice::VranaHunt);
    if !way.is_empty() {
        guide.lead(way);
        *navigation = Navigation::following(Goal::Grudge);
    }
}

/// Leaves the engine where the raider fell.
#[allow(clippy::too_many_arguments)]
pub(super) fn drop(
    mut commands: Commands,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    mut fallen: MessageReader<Fallen>,
    cars: Query<&Transform, With<Car>>,
    engines: Query<Entity, With<Engine>>,
    mut story: ResMut<Story>,
    mut navigation: ResMut<Navigation>,
    mut guide: ResMut<Guide>,
    mut notices: MessageWriter<GameNotice>,
) {
    let height = &terrain.height;
    for Fallen(at) in fallen.read() {
        if let Some(errand) = &mut story.errand
            && matches!(errand.grudge, Grudge::Hunted { .. })
        {
            errand.grudge = Grudge::Fallen(at.xz());
            notices.write(GameNotice::VranaDown);
            if navigation.target == Some(Goal::Grudge) {
                *navigation = default();
                *guide = default();
            }
        }
    }
    let lies = match &story.errand {
        Some(errand) => match errand.grudge {
            Grudge::Fallen(at) => Some(at),
            _ => None,
        },
        None => None,
    };
    let Some(at) = lies else {
        for engine in &engines {
            commands.entity(engine).try_despawn();
        }
        return;
    };
    let near = cars
        .iter()
        .any(|car| car.translation.xz().distance(at) < 400.0);
    if !near || !engines.is_empty() {
        return;
    }
    let ground = height.height(at.x, at.y).max(height.water_surface(at));
    let engine = commands
        .spawn((
            Name::new("Stolen engine"),
            Engine,
            Mesh3d(model_mesh(&server, PARTS, ENGINE)),
            MeshMaterial3d(model_material(&server, PARTS)),
            Transform::from_translation(at.extend(ground).xzy()),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    commands.spawn((
        PointLight {
            color: Color::srgb(0.45, 0.78, 1.0),
            intensity: 3.0e5,
            range: 22.0,
            ..default()
        },
        Transform::from_xyz(0.0, 2.0, 0.0),
        ChildOf(engine),
    ));
}

/// Puts the engine into the car that drives up to it.
pub(super) fn take(
    mut commands: Commands,
    cars: Query<&Transform, With<Car>>,
    mut story: ResMut<Story>,
    mut notices: MessageWriter<GameNotice>,
) {
    let (Ok(car), Some(errand)) = (cars.single(), &story.errand) else {
        return;
    };
    let Grudge::Fallen(at) = errand.grudge else {
        return;
    };
    if car.translation.xz().distance(at) > REACH {
        return;
    }
    if let Some(errand) = &mut story.errand {
        errand.grudge = Grudge::Carried;
    }
    let place = car.translation;
    commands.burst(move |p| p.flare(place, Vec3::new(0.4, 0.8, 1.0), 14.0, 0.7));
    commands.write_message(SoundCue::flat(Sfx::PartFound));
    notices.write(GameNotice::StolenEngine);
}
