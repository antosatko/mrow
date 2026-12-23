//! The river monitor and gunboats among the Spires: one flotilla moored at
//! the pier and two lying off it, near and deep, with their guns trained,
//! which fire now and then for show; and the two wrecks off the Reefs, dark
//! and silent. Nothing sails or can be hurt yet.

mod guns;
mod hitboxes;
mod lights;

use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI, TAU},
};

use bevy::{
    gltf::GltfAssetLabel,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use mrow_core::state::AppState;

use guns::Gun;
pub(crate) use hitboxes::ShipPart;
use lights::Lights;

use crate::{
    GameplaySet,
    settings::PlayerSettings,
    terrain::{ReefWreck, Spires, Terrain, TerrainFocus, WATER_LEVEL, visible_range},
    textures::add_mips,
};

/// How much farther than the land is seen a flotilla is kept.
const KEEP: f32 = 60.0;
/// Nothing of a crossing is farther than this from its middle.
const LONG: f32 = 1500.0;
/// How far guns are raised that are trained on something.
const RAISED: f32 = 0.1;
/// The pier's deck over the water, and how long it is.
const PIER: f32 = 2.6;
const PIER_LONG: f32 = 80.0;
/// How far off its end the nearer ships lie: at least, and at most.
const OFFING: (f32, f32) = (85.0, 485.0);
/// How much farther off the pier the ships in the deep lie than the nearer
/// ones: at least, and at most.
const DEEPER: (f32, f32) = (120.0, 420.0);

pub(crate) struct ShipsPlugin;

impl Plugin for ShipsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flotillas>()
            .init_resource::<Smoothing>()
            .add_systems(Startup, lights::setup)
            .add_systems(OnEnter(AppState::Loading), forget)
            .add_systems(OnExit(AppState::InGame), forget)
            .add_systems(
                Update,
                (
                    station,
                    smooth_textures,
                    sway,
                    hitboxes::show,
                    lights::sweep,
                    (guns::command, guns::fire, guns::fly, guns::fade).chain(),
                )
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

    /// The same ship as a derelict.
    fn wreck(self) -> &'static str {
        match self {
            Self::Masaryk => "ships/president-masaryk-wreck.glb",
            Self::Omd(_) => "ships/omd-wreck.glb",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Masaryk => "President Masaryk",
            Self::Omd(1) => "OMd 1",
            Self::Omd(_) => "OMd 2",
        }
    }
}

/// A derelict: no lights, no crew. Of its guns only the forward ones still
/// turn.
#[derive(Component, Clone, Copy)]
pub(crate) struct Wrecked;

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
    lying: Lying,
    /// The flotilla lying there, while the car is near.
    shown: Option<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lying {
    /// Along the pier of the Spires.
    Moored,
    /// Off it.
    Off,
    /// A lone wreck off the Reefs, its bow along -Z, with its forward guns
    /// turned this way.
    Wreck(ReefWreck, f32),
}

/// The stations of the Spires and of the Reefs that came near, by their
/// cells.
#[derive(Resource, Default)]
struct Flotillas {
    spires: HashMap<IVec2, Vec<Station>>,
    reefs: HashMap<IVec2, Vec<Station>>,
}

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
        flotillas.spires.entry(cell).or_insert_with(|| {
            let pier = crossing
                .pier()
                .map(|(root, way)| (afloat(root, way), Lying::Moored));
            let offing = offing(&crossing).map(|(at, way)| (afloat(at, way), Lying::Off));
            let deep = deep(&crossing).map(|(at, way)| (afloat(at, way), Lying::Off));
            let stations = [pier, offing, deep].into_iter().flatten();
            stations
                .map(|(frame, lying)| Station {
                    frame,
                    lying,
                    shown: None,
                })
                .collect()
        });
    }
    for (cell, reef) in terrain.height.biomes.reefs(at, at, view + LONG) {
        flotillas.reefs.entry(cell).or_insert_with(|| {
            let light = reef.lighthouse().0;
            (reef.wrecks().into_iter())
                .map(|(wreck, at, bow)| {
                    let frame = afloat(at, bow);
                    let to = frame.rotation.inverse() * (light - frame.translation);
                    Station {
                        frame,
                        lying: Lying::Wreck(wreck, (-to.x).atan2(-to.z)),
                        shown: None,
                    }
                })
                .collect()
        });
    }
    let Flotillas { spires, reefs } = &mut *flotillas;
    for station in spires.values_mut().chain(reefs.values_mut()).flatten() {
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
                "Ships at {}: {:?}",
                station.frame.translation, station.lying
            );
            match station.lying {
                Lying::Moored => {}
                Lying::Off => {
                    lie_off(&mut commands, &server, root);
                    continue;
                }
                Lying::Wreck(wreck, turn) => {
                    let ship = match wreck {
                        ReefWreck::Masaryk => Ship::Masaryk,
                        ReefWreck::Omd => Ship::Omd(1),
                    };
                    let look = launch(
                        &mut commands,
                        &server,
                        root,
                        ship,
                        ship.wreck(),
                        Transform::default(),
                        1.3,
                        turn,
                        Some(Trained(turn)),
                    );
                    commands.entity(look).insert(Wrecked);
                    continue;
                }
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
            ship.model(),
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
            lines.push(hanging_line(
                Vec3::new(aside - aside.signum() * half, high, -along),
                Vec3::new(edge * aside.signum(), PIER + 0.3, -ashore),
                0.09,
            ));
        }
    }
    lines
}

/// A rope from `a` to `b`, hanging by this share of its length.
pub(crate) fn hanging_line(a: Vec3, b: Vec3, sag: f32) -> Mesh {
    const STEPS: usize = 12;
    const SIDES: usize = 6;
    const THICK: f32 = 0.035;
    let along = (b - a).normalize_or(Vec3::Z);
    let side = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(along);
    let sag = a.distance(b) * sag;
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
    crossing.offing(&hulls(), OFFING)
}

/// Where more ships lie, farther out in the deep than those of `offing`.
fn deep(crossing: &Spires) -> Option<(Vec2, Vec2)> {
    let (near, _) = offing(crossing)?;
    let (root, way) = crossing.pier()?;
    let off = near.distance(root + way * PIER_LONG);
    crossing.offing(&hulls(), (off + DEEPER.0, off + DEEPER.1))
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
            ship.model(),
            place,
            1.0,
            i as f32 * 2.3,
            Some(Trained(-turn)),
        );
    }
}

/// Puts a ship on the water and gives the entity of its look.
#[allow(clippy::too_many_arguments)]
fn launch(
    commands: &mut Commands,
    server: &AssetServer,
    root: Entity,
    ship: Ship,
    model: &'static str,
    place: Transform,
    roll: f32,
    phase: f32,
    trained: Option<Trained>,
) -> Entity {
    let hull = commands
        .spawn((
            Name::new(ship.name()),
            place,
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    hitboxes::fit(commands, hull, ship);
    let small = if ship == Ship::Masaryk { 1.0 } else { 1.9 };
    let mut look = commands.spawn((
        ship,
        Afloat {
            roll: roll * small,
            phase,
        },
        WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(model))),
        Transform::default(),
        ChildOf(hull),
    ));
    look.observe(fit_out);
    if let Some(trained) = trained {
        look.insert(trained);
    }
    look.id()
}

/// Sets what differs between ships of one model, once it is there.
fn fit_out(
    ready: On<WorldInstanceReady>,
    ships: Query<(&Ship, Option<&Trained>, Has<Wrecked>)>,
    children: Query<&Children>,
    mut parts: Query<(&Name, &mut Transform)>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    materials: Res<Assets<StandardMaterial>>,
    mut smoothing: ResMut<Smoothing>,
    lights: Res<Lights>,
    mut commands: Commands,
) {
    let Ok((ship, trained, wrecked)) = ships.get(ready.entity) else {
        return;
    };
    if !wrecked {
        lights::hang(&mut commands, &lights, ready.entity, *ship);
    }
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
        if wrecked {
            if let Some(Trained(turn)) = trained
                && matches!(name.as_str(), "turret-fore" | "gun-fore")
            {
                place.rotation = Quat::from_rotation_y(*turn);
            } else if matches!(name.as_str(), "guns-fore" | "barrel-fore") {
                place.rotation = Quat::from_rotation_x(RAISED);
            }
            continue;
        }
        if name.as_str() == "searchlight" {
            // Moored, it looks over the open water beside the pier.
            let home = trained.map_or(FRAC_PI_2, |trained| trained.0);
            lights::light(&mut commands, &lights, part, home);
            continue;
        }
        let Some(Trained(turn)) = trained else {
            continue;
        };
        match name.as_str() {
            "turret-fore" | "turret-aft" | "gun-fore" | "gun-aft" | "mg-fore" | "mg-aft" => {
                place.rotation = Quat::from_rotation_y(*turn)
            }
            "guns-fore" | "guns-aft" | "barrel-fore" | "barrel-aft" => {
                place.rotation = Quat::from_rotation_x(RAISED);
                let aft = name.ends_with("-aft");
                let gun = Gun::new(ready.entity, *ship, aft, place.translation);
                commands.entity(part).insert(gun);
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
pub(crate) struct Smoothing(HashMap<AssetId<Image>, Texture>);

pub(crate) struct Texture {
    /// The materials that show it.
    users: Vec<AssetId<StandardMaterial>>,
    task: Option<Task<Image>>,
    done: bool,
}

impl Smoothing {
    /// Has the textures of `material`, whose id this is, smoothed.
    pub(crate) fn want(&mut self, id: AssetId<StandardMaterial>, material: &StandardMaterial) {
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
