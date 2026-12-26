//! The ghost's errand: its lost parts lie around the swamp, each in a patch
//! of glowing mushrooms. The car picks them up by driving there and gives
//! them back by driving up to the ghost, as many at a time as it likes.

use std::f32::consts::TAU;

use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use super::{
    Act, Event,
    ghost::Ghost,
    story::{Ending, Errand, Fate, Grudge, LostPart, Story},
    talk::Line,
};
use crate::{
    assets::{model_material, model_mesh, model_paint},
    audio::{Drone, Sfx, SoundCue},
    car::Car,
    notifications::GameNotice,
    particles::{self, Burst as _},
    terrain::{SplitMix, Terrain, TerrainHeight},
};

const PARTS: &str = "props/ghost-parts.glb";
const RING: &str = "props/glow-mushrooms-3.glb";
/// Smaller patches about the ring.
const PATCHES: [&str; 3] = [
    "props/glow-mushrooms.glb",
    "props/glow-mushrooms-1.glb",
    "props/glow-mushrooms-2.glb",
];
/// How far from the body the parts lie, in metres, and tries to find a place.
const OUT: (f32, f32) = (110.0, 280.0);
const TRIES: usize = 60;
/// How near the car takes a part, and gives it back.
const REACH: f32 = 4.6;
const GIVES: f32 = 15.0;
/// How far from the body they are still there.
const SEEN: f32 = 700.0;

/// Where the parts of the errand at a spot lie, once worked out.
#[derive(Resource, Default)]
pub(crate) struct Sites {
    of: Option<Vec3>,
    search: Option<Task<[Vec3; 4]>>,
    found: Option<[Vec3; 4]>,
}

impl Sites {
    pub(crate) fn found(&self) -> Option<[Vec3; 4]> {
        self.found
    }
}

pub(super) fn reset(mut sites: ResMut<Sites>) {
    *sites = default();
}

/// Patches of mushrooms around one of the parts.
#[derive(Component)]
pub(super) struct Lying(LostPart);

/// Works out where the parts lie: always the same places for a spot.
pub(super) fn seek(terrain: Res<Terrain>, story: Res<Story>, mut sites: ResMut<Sites>) {
    let Some(errand) = &story.errand else {
        return;
    };
    if sites.of != Some(errand.spot) {
        let (height, spot) = (terrain.height.clone(), errand.spot);
        *sites = Sites {
            of: Some(spot),
            search: Some(AsyncComputeTaskPool::get().spawn(async move { scatter(&height, spot) })),
            found: None,
        };
    }
    if let Some(task) = &mut sites.search
        && let Some(found) = block_on(poll_once(task))
    {
        sites.search = None;
        sites.found = Some(found);
    }
}

fn scatter(height: &TerrainHeight, spot: Vec3) -> [Vec3; 4] {
    let mut rng = SplitMix::new(0x9A27, spot.xz().as_ivec2());
    let first = rng.unit() * TAU;
    std::array::from_fn(|index| {
        let mut best = (f32::MAX, spot);
        for _ in 0..TRIES {
            let turn = first + (index as f32 + 0.7 * (rng.unit() - 0.5)) / 4.0 * TAU;
            let at = spot.xz() + Vec2::from_angle(turn) * (OUT.0 + (OUT.1 - OUT.0) * rng.unit());
            let ground = height.height(at.x, at.y);
            let deep = (height.water_surface(at) - ground).max(0.0);
            let steep = 1.0 - height.normal(at.x, at.y, 3.0).y;
            let built = height.on_road(at) || height.on_site(at, 6.0);
            let worse = deep + steep * 4.0 + if built { 10.0 } else { 0.0 };
            if worse < best.0 {
                best = (worse, at.extend(ground).xzy());
            }
            if worse < 0.12 {
                break;
            }
        }
        best.1
    })
}

/// Lays out the parts still lost, and takes away what is no longer.
pub(super) fn place(
    mut commands: Commands,
    server: Res<AssetServer>,
    terrain: Res<Terrain>,
    story: Res<Story>,
    sites: Res<Sites>,
    cars: Query<&Transform, With<Car>>,
    lying: Query<(Entity, &Lying)>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let near = |errand: &&Errand| errand.spot.distance(car.translation) < SEEN;
    let errand = story.errand.as_ref().filter(near);
    let lost =
        |part: LostPart| errand.is_some_and(|errand| errand.parts[part as usize] == Fate::Lost);
    for (entity, part) in &lying {
        if !lost(part.0) {
            commands.entity(entity).try_despawn();
        }
    }
    let Some(found) = sites.found.filter(|_| errand.is_some()) else {
        return;
    };
    for part in LostPart::ALL {
        if lost(part) && !lying.iter().any(|(_, there)| there.0 == part) {
            lay(
                &mut commands,
                &server,
                &terrain.height,
                part,
                found[part as usize],
            );
        }
    }
}

fn lay(
    commands: &mut Commands,
    server: &AssetServer,
    height: &TerrainHeight,
    part: LostPart,
    at: Vec3,
) {
    let mut rng = SplitMix::new(0x305, at.xz().as_ivec2());
    let root = commands
        .spawn((
            Name::new("Lost part"),
            Lying(part),
            Drone {
                sfx: Sfx::MushroomGlow,
                reach: 6.0,
                speed: 1.0,
                level: 1.0,
            },
            Transform::from_translation(at),
            Visibility::default(),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    let slope = Quat::from_rotation_arc(Vec3::Y, height.normal(at.x, at.z, 1.5));
    commands.spawn((
        Mesh3d(model_mesh(server, PARTS, part as usize)),
        MeshMaterial3d(model_material(server, PARTS)),
        Transform::from_rotation(slope * Quat::from_rotation_y(rng.unit() * TAU)),
        ChildOf(root),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb(0.35, 0.95, 0.85),
            intensity: 2.2e5,
            range: 24.0,
            ..default()
        },
        Transform::from_xyz(0.0, 2.2, 0.0),
        ChildOf(root),
    ));
    let mut grow = |path: &'static str, off: Vec2, size: f32| {
        let here = at.xz() + off;
        let ground = height.height(here.x, here.y) - at.y;
        let normal = height.normal(here.x, here.y, 1.0);
        let turned =
            Quat::from_rotation_arc(Vec3::Y, normal) * Quat::from_rotation_y(rng.unit() * TAU);
        for mesh in 0..2 {
            commands.spawn((
                Mesh3d(model_mesh(server, path, mesh)),
                MeshMaterial3d(model_paint(server, path, mesh)),
                Transform::from_xyz(off.x, ground, off.y)
                    .with_rotation(turned)
                    .with_scale(Vec3::splat(size)),
                ChildOf(root),
            ));
        }
    };
    grow(RING, Vec2::ZERO, 1.0);
    for index in 0..7 {
        let turn = index as f32 / 7.0 * TAU + 0.4;
        let out = 2.8 + 1.4 * (index % 3) as f32;
        let size = 1.0 + 0.35 * (index % 2) as f32;
        grow(PATCHES[index % 3], Vec2::from_angle(turn) * out, size);
    }
}

/// Puts a part the car drives up to into it.
pub(super) fn gather(
    mut commands: Commands,
    cars: Query<&Transform, With<Car>>,
    sites: Res<Sites>,
    mut story: ResMut<Story>,
    mut notices: MessageWriter<GameNotice>,
) {
    let (Ok(car), Some(found)) = (cars.single(), sites.found) else {
        return;
    };
    let Some(errand) = &story.errand else {
        return;
    };
    let reached = LostPart::ALL.into_iter().find(|part| {
        let index = *part as usize;
        errand.parts[index] == Fate::Lost
            && found[index].xz().distance(car.translation.xz()) < REACH
    });
    let (Some(part), Some(errand)) = (reached, &mut story.errand) else {
        return;
    };
    errand.parts[part as usize] = Fate::Carried;
    let at = found[part as usize] + Vec3::Y * 0.6;
    commands.burst(move |p| p.flare(at, Vec3::new(0.3, 1.0, 0.85), 12.0, 0.6));
    commands.write_message(SoundCue::flat(Sfx::PartFound));
    notices.write(GameNotice::LostPart(part));
    info!("Found the ghost's {}", part.key());
}

/// Gives the ghost what the car brings it. The last part has it tell of its
/// grudge, and its engine sets it free.
pub(super) fn hand_over(
    mut commands: Commands,
    cars: Query<&Transform, With<Car>>,
    ghosts: Query<&Ghost>,
    mut event: ResMut<Event>,
    mut story: ResMut<Story>,
    mut notices: MessageWriter<GameNotice>,
) {
    if event.act != Act::Errand {
        return;
    }
    let Ok(car) = cars.single() else {
        return;
    };
    let near = |ghost: &&Ghost| ghost.at().distance(car.translation) < GIVES;
    let Some(ghost) = ghosts.iter().find(near) else {
        return;
    };
    let at = ghost.at();
    let Some(errand) = &story.errand else {
        return;
    };
    let carried = LostPart::ALL
        .into_iter()
        .rfind(|part| errand.parts[*part as usize] == Fate::Carried);
    let brings = errand.grudge == Grudge::Carried;
    if carried.is_none() && !brings {
        return;
    }
    let tint = Vec3::new(0.4, 0.8, 1.0);
    commands.burst(move |p| {
        p.flare(at, tint, 14.0, 0.8);
        particles::arc_spark(p, at, 1.4);
    });
    commands.write_message(SoundCue::at(Sfx::PartFitted, at));
    if brings {
        story.errand = None;
        story.grave = None;
        story.ending = Some(Ending::Helped);
        event.enter(Act::Left);
        event.released = true;
        event.talk.say(&[Line::Engine, Line::Freed]);
        notices.write(GameNotice::GhostFreed);
        return;
    }
    let (Some(last), Some(errand)) = (carried, &mut story.errand) else {
        return;
    };
    for part in &mut errand.parts {
        if *part == Fate::Carried {
            *part = Fate::Returned;
        }
    }
    if errand.whole() && errand.grudge == Grudge::Untold {
        errand.grudge = Grudge::Told;
        (event.talk).say(&[Line::Back(last), Line::Whole, Line::Grudge, Line::Hunt]);
    } else {
        event.talk.say(&[Line::Back(last)]);
    }
}
