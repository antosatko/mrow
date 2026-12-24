//! The waves on the Reefs: shows the sea over them, whose mesh `sea.wesl`
//! lifts, and throws up spray where a wave strikes rock and out of the
//! blowhole. The swell itself is `terrain/reefs/surf.rs`.

use std::{collections::HashMap, sync::Arc};

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};
use mrow_core::state::AppState;

use crate::{
    audio::{Sfx, SoundCue},
    environment::{Sea, SeaMaterial, Waves, surf_material},
    particles::{self, Particles},
    settings::PlayerSettings,
    terrain::{Reef, Terrain, TerrainFocus, WATER_LEVEL, visible_range, wave_at, wave_size},
    weather::Weather,
};

/// How far away spray shows, and breaking waves are heard.
const SEEN: f32 = 420.0;
const HEARD: f32 = 120.0;
/// Least seconds between two waves heard to break.
const QUIET: f32 = 0.7;
/// How much higher waves run in a storm.
const STORM: f32 = 0.6;
/// How long the blowhole spouts, in seconds, and the smallest wave that
/// drives it.
const SPOUTS: f32 = 1.3;
const DRIVES: f32 = 0.62;

struct Water {
    reef: Arc<Reef>,
    building: Option<Task<Vec<(Mesh, Vec2)>>>,
    material: Handle<SeaMaterial>,
    /// Holds the tiles, once they are built.
    shown: Option<Entity>,
    /// The last wave that struck each place.
    struck: Vec<f32>,
}

/// The sea over the coasts that are near, and the waves' clock.
#[derive(Resource, Default)]
pub(crate) struct ReefSurf {
    coasts: HashMap<IVec2, Water>,
    /// The time the shaders go by, and how much higher waves run than usual.
    now: f32,
    gain: f32,
}

impl ReefSurf {
    /// How far the waves lift the sea at `at`.
    pub(crate) fn lift(&self, at: Vec2) -> f32 {
        (self.coasts.values())
            .filter(|water| water.shown.is_some())
            .map(|water| water.reef.lift(at, self.now) * self.gain)
            .sum()
    }
}

pub(super) fn forget(mut surf: ResMut<ReefSurf>) {
    *surf = default();
}

/// Starts on the sea of coasts that come into view, and drops it again.
pub(super) fn find(
    mut surf: ResMut<ReefSurf>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    waves: Res<Waves>,
    mut materials: ResMut<Assets<SeaMaterial>>,
    mut commands: Commands,
) {
    let at = focus.0.xz();
    let view = visible_range(settings.graphics.view_chunks()).y;
    for (cell, reef) in terrain.height.biomes.reefs(at, at, view + 1500.0) {
        if !reef.claims(at, view) {
            continue;
        }
        surf.coasts.entry(cell).or_insert_with(|| {
            let source = reef.clone();
            let task = AsyncComputeTaskPool::get().spawn(async move { tiles(&source) });
            Water {
                reef,
                building: Some(task),
                material: materials.add(surf_material(&waves)),
                shown: None,
                struck: Vec::new(),
            }
        });
    }
    surf.coasts.retain(|_, water| {
        let keep = water.reef.claims(at, view + 200.0);
        if !keep && let Some(shown) = water.shown {
            commands.entity(shown).try_despawn();
        }
        keep
    });
}

/// The sea's meshes, each about its own middle in the world.
fn tiles(reef: &Reef) -> Vec<(Mesh, Vec2)> {
    (reef.water().into_iter())
        .map(|tile| {
            let count = tile.points.len();
            let sum: Vec2 = tile.points.iter().map(|(at, _)| *at).sum();
            let middle = reef.to_world(sum / count as f32);
            let mut positions = Vec::with_capacity(count);
            let mut normals = Vec::with_capacity(count);
            let (mut waves, mut shores) = (Vec::new(), Vec::new());
            for (at, swell) in &tile.points {
                let at = reef.to_world(*at) - middle;
                positions.push([at.x, 0.0, at.y]);
                // The way the waves run lies in the normal, longer against
                // its height the slower they are.
                let way = reef.turned(swell.way());
                normals.push(Vec3::new(way.x, 0.25, way.y).normalize().to_array());
                let (wave, shore) = swell.packed();
                waves.push(wave);
                shores.push(shore);
            }
            let mut indices = tile.indices;
            // The coast's frame is a mirror image of the world.
            for corners in indices.chunks_exact_mut(3) {
                corners.swap(1, 2);
            }
            let mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, waves)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, shores)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0, 0.0, 0.0, 1.0]; count])
            .with_inserted_indices(Indices::U32(indices));
            (mesh, middle)
        })
        .collect()
}

/// Puts up the sea that is built.
pub(super) fn show(
    mut surf: ResMut<ReefSurf>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for water in surf.coasts.values_mut() {
        let Some(tiles) = (water.building.as_mut()).and_then(|task| block_on(poll_once(task)))
        else {
            continue;
        };
        water.building = None;
        let root = commands
            .spawn((
                Name::new("Surf"),
                Transform::from_xyz(0.0, WATER_LEVEL, 0.0),
                Visibility::default(),
                DespawnOnExit::<AppState>(AppState::InGame),
            ))
            .id();
        for (mesh, middle) in tiles {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(water.material.clone()),
                NotShadowCaster,
                Transform::from_translation(middle.extend(0.0).xzy()),
                ChildOf(root),
            ));
        }
        water.shown = Some(root);
    }
}

/// Cuts the sea over the Reefs out of the disc round the car while they draw
/// their own, and keeps that one's look current.
pub(super) fn follow(
    surf: Res<ReefSurf>,
    seas: Query<&MeshMaterial3d<SeaMaterial>, With<Sea>>,
    settings: Res<PlayerSettings>,
    mut materials: ResMut<Assets<SeaMaterial>>,
) {
    let range = visible_range(settings.graphics.view_chunks());
    let coast = surf.coasts.values().find(|water| water.shown.is_some());
    for sea in &seas {
        let left_out = materials
            .get(sea)
            .is_some_and(|sea| sea.extension.leaves_out());
        if left_out == coast.is_some() {
            continue;
        }
        if let Some(mut sea) = materials.get_mut(sea) {
            let (middle, half) = coast.map_or_else(default, |water| water.reef.sea());
            let out = coast.map_or(Vec2::Y, |water| water.reef.out());
            sea.extension.leave_out(middle, out, half);
        }
    }
    for water in surf.coasts.values() {
        let stale = (materials.get(&water.material))
            .is_some_and(|sea| sea.extension.surf() != (surf.gain, range));
        if stale && let Some(mut sea) = materials.get_mut(&water.material) {
            sea.extension.set_surf(surf.gain, range);
        }
    }
}

/// Keeps the waves' clock and height; the height in steps, since every
/// change uploads the material again.
pub(super) fn roll(time: Res<Time>, weather: Res<Weather>, mut surf: ResMut<ReefSurf>) {
    surf.now = time.elapsed_secs_wrapped();
    let gain = 1.0 + STORM * weather.look().storm;
    surf.gain = (gain * 32.0).round() / 32.0;
}

/// Spray, and the sound of it, where a wave's crest has just come in.
pub(super) fn strike(
    time: Res<Time<avian3d::prelude::Physics>>,
    mut surf: ResMut<ReefSurf>,
    mut particles: ResMut<Particles>,
    focus: Res<TerrainFocus>,
    mut cues: MessageWriter<SoundCue>,
    mut quiet: Local<f32>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    *quiet -= dt;
    let (now, gain) = (surf.now, surf.gain);
    let mut loudest: Option<(f32, Vec3, f32)> = None;
    for water in surf
        .coasts
        .values_mut()
        .filter(|water| water.shown.is_some())
    {
        let strikes = water.reef.strikes();
        water.struck.resize(strikes.len(), f32::MAX);
        for (strike, last) in strikes.iter().zip(&mut water.struck) {
            let (wave, since) = wave_at(now, strike.late);
            if *last == wave {
                continue;
            }
            let first = *last == f32::MAX;
            *last = wave;
            // Not all at once when the coast appears.
            if first || since > 0.4 {
                continue;
            }
            let at = water
                .reef
                .to_world(strike.at)
                .extend(WATER_LEVEL + 0.4)
                .xzy();
            if !particles.seen_within(at, SEEN) {
                continue;
            }
            // Some fall flat, some burst.
            let luck = particles.between(0.6, 1.35);
            let size = strike.force * wave_size(wave) * gain * luck * 1.5;
            if size < 0.3 {
                continue;
            }
            let out = water.reef.turned(strike.out).extend(0.0).xzy();
            particles::breaker(&mut particles, at, out, size.min(2.4));
            let loud = size / (1.0 + at.distance(focus.0) / 25.0);
            if loudest.is_none_or(|(most, ..)| loud > most) {
                loudest = Some((loud, at, size));
            }
        }
    }
    if let Some((_, at, size)) = loudest
        && *quiet <= 0.0
        && at.distance(focus.0) < HEARD
    {
        *quiet = QUIET;
        cues.write(SoundCue::at(Sfx::Breaker, at).gain((0.25 + 0.35 * size).min(1.0)));
    }
}

/// Every good wave drives the blowhole.
pub(super) fn spout(
    time: Res<Time<avian3d::prelude::Physics>>,
    surf: Res<ReefSurf>,
    mut particles: ResMut<Particles>,
    mut cues: MessageWriter<SoundCue>,
    mut heard: Local<f32>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for water in surf.coasts.values().filter(|water| water.shown.is_some()) {
        let Some((mouth, late)) = water.reef.blowhole() else {
            continue;
        };
        let (wave, since) = wave_at(surf.now, late);
        let size = wave_size(wave) * surf.gain;
        if since > SPOUTS || size < DRIVES || !particles.seen_within(mouth, SEEN) {
            continue;
        }
        let force = (1.0 - since / SPOUTS) * size.min(1.3);
        particles::spout(&mut particles, mouth, force, dt);
        if *heard != wave {
            *heard = wave;
            cues.write(SoundCue::at(Sfx::Breaker, mouth).gain(0.9));
        }
    }
}
