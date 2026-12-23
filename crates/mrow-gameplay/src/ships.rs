//! The river monitor and gunboats among the Spires: one flotilla moored at
//! the pier and one lying off it with its guns trained. They only stand
//! there: nothing sails, shoots or can be hurt yet.

use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI, TAU},
};

use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    settings::PlayerSettings,
    terrain::{Spires, Terrain, TerrainFocus, WATER_LEVEL, visible_range},
    textures::add_mips,
};

/// How much farther than the land is seen a flotilla is kept.
const KEEP: f32 = 60.0;
/// Nothing of a crossing is farther than this from its middle.
const LONG: f32 = 1500.0;
/// How far guns are raised that are trained on something.
const RAISED: f32 = 0.1;
/// The pier's deck over the water.
const PIER: f32 = 2.6;

pub(crate) struct ShipsPlugin;

impl Plugin for ShipsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flotillas>()
            .init_resource::<Smoothing>()
            .add_systems(OnEnter(AppState::Loading), forget)
            .add_systems(OnExit(AppState::InGame), forget)
            .add_systems(
                Update,
                (station, smooth_textures, sway)
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ship {
    Masaryk,
    /// The gunboat of this number, 1 or 2.
    Omd(u8),
}

impl Ship {
    fn model(self) -> &'static str {
        match self {
            Self::Masaryk => "ships/president-masaryk.glb",
            Self::Omd(_) => "ships/omd.glb",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Masaryk => "President Masaryk",
            Self::Omd(1) => "OMd 1",
            Self::Omd(_) => "OMd 2",
        }
    }

    /// What a car bumps into and may stand on, by the lines and fittings of
    /// `tools/blender_masaryk.py` and `tools/blender_omd.py`.
    fn shape(self) -> Collider {
        // The deck's outline: half breadths along the ship, bow first.
        let (lines, deck, keel): (&[(f32, f32)], f32, f32) = match self {
            Self::Masaryk => (
                &[
                    (-25.0, 0.1),
                    (-21.5, 1.4),
                    (-16.0, 2.62),
                    (-7.0, 3.0),
                    (9.0, 3.0),
                    (16.0, 2.8),
                    (25.0, 2.05),
                ],
                1.41,
                -1.0,
            ),
            Self::Omd(_) => (
                &[
                    (-10.5, 0.1),
                    (-7.0, 1.3),
                    (-2.0, 2.0),
                    (5.0, 2.0),
                    (10.5, 1.3),
                ],
                1.2,
                -0.9,
            ),
        };
        // Middle and size of what stands on it.
        let boxes: &[([f32; 3], [f32; 3])] = match self {
            Self::Masaryk => &[
                ([0.0, 2.3, -14.5], [2.6, 1.9, 2.6]),
                ([0.0, 3.1, -10.0], [3.4, 3.4, 5.0]),
                ([0.0, 3.0, -3.0], [2.8, 3.2, 5.0]),
                ([0.0, 2.6, 7.0], [2.4, 2.4, 3.6]),
                ([0.0, 2.3, 14.3], [2.6, 1.9, 2.6]),
                ([-1.55, 1.9, 21.2], [0.7, 1.1, 6.4]),
                ([1.55, 1.9, 21.2], [0.7, 1.1, 6.4]),
            ],
            Self::Omd(_) => &[
                ([0.0, 1.9, -7.3], [0.8, 1.6, 0.9]),
                ([0.0, 1.9, -2.0], [2.8, 1.4, 7.0]),
                ([0.0, 2.5, 2.2], [2.0, 2.7, 1.6]),
                ([0.0, 1.7, 4.8], [2.0, 1.2, 3.6]),
            ],
        };
        let corners: Vec<Vec3> = (lines.iter())
            .flat_map(|&(z, half)| [-half, half].map(|x| (x, z)))
            .flat_map(|(x, z)| [Vec3::new(x, deck, z), Vec3::new(x * 0.9, keel, z)])
            .collect();
        let hull = Collider::convex_hull(&corners).expect("a hull has breadth, length and depth");
        let mut parts = vec![(Vec3::ZERO, Quat::IDENTITY, hull)];
        parts.extend(boxes.iter().map(|&(at, [x, y, z])| {
            let solid = Collider::cuboid(x, y, z);
            (Vec3::from_array(at), Quat::IDENTITY, solid)
        }));
        Collider::compound(parts)
    }
}

/// The way a ship's guns are trained, about its upright axis from the bow;
/// without it they lie fore and aft.
#[derive(Component, Clone, Copy)]
pub(crate) struct Trained(f32);

/// A ship's look, moved by the sea: how far it rolls, and where in its roll
/// it began.
#[derive(Component)]
struct Afloat {
    roll: f32,
    phase: f32,
}

/// A place for ships in the world: its own frame has the water at height 0.
struct Station {
    frame: Transform,
    moored: bool,
    /// The flotilla lying there, while the car is near.
    shown: Option<Entity>,
}

/// The stations of the crossings that came near.
#[derive(Resource, Default)]
struct Flotillas(HashMap<IVec2, Vec<Station>>);

fn forget(mut flotillas: ResMut<Flotillas>, mut smoothing: ResMut<Smoothing>) {
    *flotillas = default();
    smoothing.0.clear();
}

/// A frame on the water at `at` whose -Z runs `way`.
fn afloat(at: Vec2, way: Vec2) -> Transform {
    Transform::from_translation(at.extend(WATER_LEVEL).xzy())
        .with_rotation(Quat::from_rotation_y((-way.x).atan2(-way.y)))
}

/// Brings flotillas in as the car comes near their stations, and takes them
/// away behind it.
fn station(
    mut flotillas: ResMut<Flotillas>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    server: Res<AssetServer>,
    rope: Option<Res<Rope>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let at = focus.0.xz();
    let view = visible_range(settings.graphics.view_chunks()).y;
    // By their middles, which are far from their shores.
    for (cell, crossing) in terrain.height.biomes.crossings(at, at, view + LONG) {
        if !crossing.claims(at, view) {
            continue;
        }
        flotillas.0.entry(cell).or_insert_with(|| {
            let pier = crossing.pier().map(|(root, way)| (afloat(root, way), true));
            let offing = offing(&crossing).map(|(at, way)| (afloat(at, way), false));
            let stations = [pier, offing].into_iter().flatten();
            stations
                .map(|(frame, moored)| Station {
                    frame,
                    moored,
                    shown: None,
                })
                .collect()
        });
    }
    for station in flotillas.0.values_mut().flatten() {
        let away = station.frame.translation.xz().distance(at);
        if away > view + KEEP {
            if let Some(shown) = station.shown.take() {
                commands.entity(shown).try_despawn();
            }
        } else if away < view && station.shown.is_none() {
            let root = commands
                .spawn((
                    Name::new("Flotilla"),
                    station.frame,
                    Visibility::default(),
                    DespawnOnExit::<AppState>(AppState::InGame),
                ))
                .id();
            station.shown = Some(root);
            info!(
                "Ships at {}, moored: {}",
                station.frame.translation, station.moored
            );
            if !station.moored {
                lie_off(&mut commands, &server, root);
                continue;
            }
            let look = match &rope {
                Some(rope) => rope.0.clone(),
                None => {
                    let look = materials.add(StandardMaterial {
                        base_color: Color::srgb(0.36, 0.29, 0.2),
                        perceptual_roughness: 1.0,
                        reflectance: 0.2,
                        ..default()
                    });
                    commands.insert_resource(Rope(look.clone()));
                    look
                }
            };
            for line in moor(&mut commands, &server, root) {
                commands.spawn((
                    Name::new("Mooring line"),
                    Mesh3d(meshes.add(line)),
                    MeshMaterial3d(look.clone()),
                    Transform::default(),
                    ChildOf(root),
                ));
            }
        }
    }
}

#[derive(Resource)]
struct Rope(Handle<StandardMaterial>);

/// Ships along both sides of the pier, bows to the shore, and the lines that
/// hold them. Here -Z runs out along the pier.
fn moor(commands: &mut Commands, server: &AssetServer, root: Entity) -> Vec<Mesh> {
    // Place beside and along the pier, how far fore and aft its lines leave
    // it, and from how far off its middle and how high.
    let berths = [
        (Ship::Masaryk, (12.1, 53.0), (20.0, 2.3, 1.75)),
        (Ship::Omd(1), (-6.4, 46.0), (8.6, 0.9, 1.75)),
        (Ship::Omd(2), (-11.2, 69.5), (8.6, 0.9, 1.75)),
    ];
    let mut lines = Vec::new();
    for (i, (ship, (aside, along), (reach, half, high))) in berths.into_iter().enumerate() {
        let place =
            Transform::from_xyz(aside, 0.0, -along).with_rotation(Quat::from_rotation_y(PI));
        launch(
            commands,
            server,
            root,
            ship,
            place,
            0.35,
            i as f32 * 1.7,
            None,
        );
        for end in [-1.0, 1.0] {
            let along = along + end * reach;
            let ashore = (along + end * 2.5).clamp(5.0, 79.0);
            // The landing at the pier's end is wider.
            let edge = if ashore > 67.0 { 7.85 } else { 3.15 };
            lines.push(line(
                Vec3::new(aside - aside.signum() * half, high, -along),
                Vec3::new(edge * aside.signum(), PIER + 0.3, -ashore),
            ));
        }
    }
    lines
}

/// A rope hanging from `a` to `b`.
fn line(a: Vec3, b: Vec3) -> Mesh {
    const STEPS: usize = 12;
    const SIDES: usize = 6;
    const THICK: f32 = 0.035;
    let along = (b - a).normalize_or(Vec3::Z);
    let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(along);
    let sag = a.distance(b) * 0.09;
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for step in 0..=STEPS {
        let t = step as f32 / STEPS as f32;
        let middle = a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        for i in 0..SIDES {
            let (sin, cos) = (i as f32 / SIDES as f32 * TAU).sin_cos();
            let out = side * cos + up * sin;
            positions.push(middle + out * THICK);
            normals.push(out);
            if step < STEPS {
                let ring = (step * SIDES) as u32;
                let (here, next) = (ring + i as u32, ring + ((i + 1) % SIDES) as u32);
                let on = SIDES as u32;
                indices.extend([here, here + on, next, next, here + on, next + on]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, crate::graphics::BUILT_MESH)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

/// How ships lie off the pier, in a frame whose -Z runs to it: where, and how
/// far their bows are turned from it.
const LINE: [(Ship, Vec3, f32); 3] = [
    (Ship::Masaryk, Vec3::ZERO, FRAC_PI_2),
    (Ship::Omd(1), Vec3::new(-27.0, 0.0, -24.0), FRAC_PI_2 - 0.35),
    (Ship::Omd(2), Vec3::new(20.0, 0.0, -29.0), FRAC_PI_2 - 0.15),
];

/// Points along the hulls of `LINE`: to the right, and toward the pier.
fn hulls() -> Vec<Vec2> {
    (LINE.iter())
        .flat_map(|(ship, at, turn)| {
            let half = if *ship == Ship::Masaryk { 25.0 } else { 10.5 };
            let ahead = Quat::from_rotation_y(*turn) * Vec3::NEG_Z;
            [-1.0, -0.5, 0.0, 0.5, 1.0].map(|share| {
                let point = *at + ahead * half * share;
                Vec2::new(point.x, -point.z)
            })
        })
        .collect()
}

/// Where ships lie off the pier of `crossing`, and the way to it.
pub(crate) fn offing(crossing: &Spires) -> Option<(Vec2, Vec2)> {
    crossing.offing(&hulls())
}

/// Ships in line abreast of the pier with the gunboats as a screen, all guns
/// on it. Here -Z runs to the pier.
fn lie_off(commands: &mut Commands, server: &AssetServer, root: Entity) {
    for (i, (ship, at, turn)) in LINE.into_iter().enumerate() {
        let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn));
        launch(
            commands,
            server,
            root,
            ship,
            place,
            1.0,
            i as f32 * 2.3,
            Some(Trained(-turn)),
        );
    }
}

fn launch(
    commands: &mut Commands,
    server: &AssetServer,
    root: Entity,
    ship: Ship,
    place: Transform,
    roll: f32,
    phase: f32,
    trained: Option<Trained>,
) {
    let hull = commands
        .spawn((
            Name::new(ship.name()),
            place,
            Visibility::default(),
            RigidBody::Static,
            ship.shape(),
            ChildOf(root),
        ))
        .id();
    let small = if ship == Ship::Masaryk { 1.0 } else { 1.9 };
    let mut look = commands.spawn((
        ship,
        Afloat {
            roll: roll * small,
            phase,
        },
        WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(ship.model()))),
        Transform::default(),
        ChildOf(hull),
    ));
    look.observe(fit_out);
    if let Some(trained) = trained {
        look.insert(trained);
    }
}

/// Sets what differs between ships of one model, once it is there.
fn fit_out(
    ready: On<WorldInstanceReady>,
    ships: Query<(&Ship, Option<&Trained>)>,
    children: Query<&Children>,
    mut parts: Query<(&Name, &mut Transform)>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    materials: Res<Assets<StandardMaterial>>,
    mut smoothing: ResMut<Smoothing>,
    mut commands: Commands,
) {
    let Ok((ship, trained)) = ships.get(ready.entity) else {
        return;
    };
    for part in children.iter_descendants(ready.entity) {
        if let Ok(look) = looks.get(part)
            && let Some(material) = materials.get(&look.0)
        {
            smoothing.want(look.0.id(), material);
        }
        let Ok((name, mut place)) = parts.get_mut(part) else {
            continue;
        };
        if let Some(number) = name.strip_prefix("number-")
            && *ship != Ship::Omd(number.parse().unwrap_or(0))
        {
            commands.entity(part).insert(Visibility::Hidden);
        }
        let Some(Trained(turn)) = trained else {
            continue;
        };
        match name.as_str() {
            "turret-fore" | "turret-aft" | "gun-fore" | "gun-aft" | "mg-fore" | "mg-aft"
            | "searchlight" => place.rotation = Quat::from_rotation_y(*turn),
            "guns-fore" | "guns-aft" | "barrel-fore" | "barrel-aft" => {
                place.rotation = Quat::from_rotation_x(RAISED);
            }
            _ => {}
        }
    }
}

/// The swell under the ships; the shapes cars touch stay still.
fn sway(time: Res<Time>, mut ships: Query<(&Afloat, &mut Transform)>) {
    let now = time.elapsed_secs_wrapped();
    // Each goes evenly into the hour after which this clock starts again.
    let wave = |seconds: f32, phase: f32| (now * TAU / seconds + phase).sin();
    for (afloat, mut place) in &mut ships {
        let (roll, phase) = (afloat.roll, afloat.phase);
        place.translation.y = 0.05 * roll * wave(4.5, phase);
        place.rotation = Quat::from_rotation_z(0.013 * roll * wave(6.0, phase * 1.3))
            * Quat::from_rotation_x(0.0025 * roll * wave(7.5, phase * 0.7));
    }
}

/// Textures of ships, which come without mipmaps: each is given them on the
/// task pool, as they are large.
#[derive(Resource, Default)]
struct Smoothing(HashMap<AssetId<Image>, Texture>);

struct Texture {
    /// The materials that show it.
    users: Vec<AssetId<StandardMaterial>>,
    task: Option<Task<Image>>,
    done: bool,
}

impl Smoothing {
    fn want(&mut self, id: AssetId<StandardMaterial>, material: &StandardMaterial) {
        let textures = [
            &material.base_color_texture,
            &material.normal_map_texture,
            &material.metallic_roughness_texture,
            &material.occlusion_texture,
        ];
        for texture in textures.into_iter().flatten() {
            let texture = self.0.entry(texture.id()).or_insert_with(|| Texture {
                users: Vec::new(),
                task: None,
                done: false,
            });
            if !texture.users.contains(&id) {
                texture.users.push(id);
            }
        }
    }
}

fn smooth_textures(
    mut smoothing: ResMut<Smoothing>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut busy = 0;
    let mut shown = false;
    for (id, texture) in &mut smoothing.0 {
        if texture.done {
            continue;
        }
        if let Some(task) = &mut texture.task {
            busy += 1;
            // One upload a frame.
            if !shown && let Some(image) = block_on(poll_once(task)) {
                shown = true;
                texture.done = true;
                texture.task = None;
                if images.insert(*id, image).is_ok() {
                    for user in &texture.users {
                        // Marks it changed, so that it takes the new image.
                        let _ = materials.get_mut(*user).as_deref_mut();
                    }
                }
            }
        } else if busy < 2
            && let Some(image) = images.get(*id)
        {
            busy += 1;
            if image.texture_descriptor.mip_level_count > 1 {
                texture.done = true;
                continue;
            }
            let mut image = image.clone();
            texture.task = Some(AsyncComputeTaskPool::get().spawn(async move {
                add_mips(&mut image, 1);
                let mut sampler = match &image.sampler {
                    ImageSampler::Descriptor(sampler) => sampler.clone(),
                    ImageSampler::Default => ImageSamplerDescriptor::linear(),
                };
                sampler.min_filter = ImageFilterMode::Linear;
                sampler.mag_filter = ImageFilterMode::Linear;
                sampler.mipmap_filter = ImageFilterMode::Linear;
                sampler.anisotropy_clamp = 16;
                image.sampler = ImageSampler::Descriptor(sampler);
                image
            }));
        }
    }
}
