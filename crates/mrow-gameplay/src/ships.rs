//! The patrol ship, river monitor and gunboats among the Spires: one flotilla moored at
//! the pier and two lying off it, near and deep, with their guns trained,
//! which fire now and then for show; and the three wrecks off the Reefs, dark
//! and silent. Where there are enemies those lie under the sea floor until they
//! wake (`ships/wake.rs`). Only the raft of President
//! Masaryk sails (`ships/raft.rs`).

mod guns;
mod hitboxes;
mod lights;
mod mounts;
mod raft;
mod wake;

use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI, TAU},
};

use bevy::{
    gltf::GltfAssetLabel,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use mrow_core::state::AppState;

use guns::Gun;
pub(crate) use guns::Salvo;
pub(crate) use hitboxes::ShipPart;
use lights::Lights;
use mounts::{MachineGun, Turntable};
pub(crate) use raft::{Fitting, Raft, RaftOrder, RaftTask};

use crate::{
    GameplaySet,
    settings::PlayerSettings,
    terrain::{ReefWreck, Spires, Terrain, TerrainFocus, WATER_LEVEL, visible_range},
    visits::Visits,
    weather::Weather,
};

/// Within this of the car a wreck shows, whatever the view distance.
const FROM_PIER: f32 = 360.0;
/// How much farther than the land is seen a flotilla is kept.
const KEEP: f32 = 60.0;
/// Nothing of a crossing is farther than this from its middle.
const LONG: f32 = 1500.0;
/// How far guns are raised that are trained on something.
const RAISED: f32 = 0.1;
/// The muzzles of a pair of machine guns.
const MUZZLES: [Vec3; 2] = [Vec3::new(-0.13, 0.0, -0.85), Vec3::new(0.13, 0.0, -0.85)];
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
        app.add_plugins(wake::plugin)
            .init_resource::<Flotillas>()
            .add_message::<RaftOrder>()
            .add_message::<Salvo>()
            .add_systems(Startup, lights::setup)
            .add_systems(OnEnter(AppState::Loading), forget)
            .add_systems(OnExit(AppState::InGame), forget)
            .add_systems(
                Update,
                (
                    station,
                    (sway, raft::order, raft::sail).chain(),
                    (mounts::train, mounts::turn, mounts::shoot).chain(),
                    hitboxes::show,
                    (lights::deceive, lights::sweep).chain(),
                    (guns::command, guns::obey, guns::fire, guns::fly, guns::fade).chain(),
                )
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ship {
    Masaryk,
    /// A nameless river monitor.
    Monitor,
    /// The gunboat of this number, 1 or 2.
    Omd(u8),
}

impl Ship {
    fn model(self) -> &'static str {
        match self {
            Self::Masaryk => "ships/president-masaryk.glb",
            Self::Monitor => "ships/river-monitor.glb",
            Self::Omd(_) => "ships/omd.glb",
        }
    }

    /// Half its length.
    fn half(self) -> f32 {
        match self {
            Self::Masaryk => 23.75,
            Self::Monitor => 25.0,
            Self::Omd(_) => 10.5,
        }
    }

    /// Whether it is one of the big ones, of steel.
    pub(crate) fn big(self) -> bool {
        !matches!(self, Self::Omd(_))
    }

    fn name(self) -> &'static str {
        match self {
            Self::Masaryk => "President Masaryk",
            Self::Monitor => "River monitor",
            Self::Omd(1) => "OMd 1",
            Self::Omd(_) => "OMd 2",
        }
    }
}

/// A derelict off the coast of the Reefs in this cell: no lights, no crew.
/// It lies still, or buried until it wakes (`ships/wake.rs`).
#[derive(Component, Clone, Copy)]
pub(crate) struct Wrecked(pub IVec2);

/// The way a ship's guns are trained, about its upright axis from the bow;
/// without it they lie fore and aft. Set it at any time and they turn there
/// (`ships/mounts.rs`), and the ship opens fire now and then.
#[derive(Component, Clone, Copy)]
pub(crate) struct Trained(f32);

impl Trained {
    /// Turned this far from the bow, in radians.
    pub(crate) fn toward(turn: f32) -> Self {
        Self(turn)
    }
}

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
    /// The coast it is a wreck of.
    coast: Option<IVec2>,
    /// The flotilla lying there, while the car is near.
    shown: Option<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lying {
    /// Along the pier of the Spires.
    Moored,
    /// Off it, in the lead of this ship.
    Off(Ship),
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

fn forget(mut flotillas: ResMut<Flotillas>) {
    *flotillas = default();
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
    (visits, weather): (Res<Visits>, Res<Weather>),
    mut refloat: MessageReader<wake::Refloat>,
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
            let offing =
                offing(&crossing).map(|(at, way)| (afloat(at, way), Lying::Off(Ship::Masaryk)));
            let deep =
                deep(&crossing).map(|(at, way)| (afloat(at, way), Lying::Off(Ship::Monitor)));
            let stations = [pier, offing, deep].into_iter().flatten();
            stations
                .map(|(frame, lying)| Station {
                    frame,
                    lying,
                    coast: None,
                    shown: None,
                })
                .collect()
        });
    }
    for (cell, reef) in terrain
        .height
        .biomes
        .reefs(at, at, view.max(FROM_PIER) + LONG)
    {
        flotillas.reefs.entry(cell).or_insert_with(|| {
            let light = reef.lighthouse().0;
            (reef.wrecks().into_iter())
                .map(|(wreck, at, bow)| {
                    let frame = afloat(at, bow);
                    let to = frame.rotation.inverse() * (light - frame.translation);
                    Station {
                        frame,
                        lying: Lying::Wreck(wreck, (-to.x).atan2(-to.z)),
                        coast: Some(cell),
                        shown: None,
                    }
                })
                .collect()
        });
    }
    let Flotillas { spires, reefs } = &mut *flotillas;
    for wake::Refloat(coast) in refloat.read() {
        for station in reefs.get_mut(coast).into_iter().flatten() {
            if let Some(shown) = station.shown.take() {
                commands.entity(shown).try_despawn();
            }
        }
    }
    let tonight = weather.tonight();
    for station in spires.values_mut().chain(reefs.values_mut()).flatten() {
        let away = station.frame.translation.xz().distance(at);
        // The wrecks fight whoever is on the pier, so they show from there
        // however short the view is.
        let view = if station.coast.is_some() {
            view.max(FROM_PIER)
        } else {
            view
        };
        if away > view + KEEP {
            if let Some(shown) = station.shown.take() {
                commands.entity(shown).try_despawn();
            }
        } else if away < view
            && station.shown.is_none()
            && !(station.coast)
                .is_some_and(|coast| visits.laid(coast, tonight) || visits.rested(coast))
        {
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
                Lying::Off(lead) => {
                    lie_off(&mut commands, &server, root, lead);
                    continue;
                }
                Lying::Wreck(wreck, turn) => {
                    let (ship, model) = match wreck {
                        ReefWreck::Monitor => (Ship::Monitor, "ships/river-monitor-wreck.glb"),
                        ReefWreck::Omd => (Ship::Omd(1), "ships/omd-wreck.glb"),
                    };
                    let look = launch(
                        &mut commands,
                        &server,
                        root,
                        ship,
                        model,
                        Transform::default(),
                        1.3,
                        turn,
                        Some(Trained(turn)),
                    );
                    commands
                        .entity(look)
                        .insert(Wrecked(station.coast.unwrap_or_default()));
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

/// How much bigger than a monitor a cruiser is; its frame has this scale.
pub(crate) const CRUISER: f32 = 2.3;

/// Puts a cruiser into the frame `root`, and gives its look, which can be
/// `Trained` and takes a `Salvo`.
pub(crate) fn cruiser(commands: &mut Commands, server: &AssetServer, root: Entity) -> Entity {
    let ship = Ship::Monitor;
    let guns = Some(Trained(0.0));
    launch(
        commands,
        server,
        root,
        ship,
        ship.model(),
        Transform::default(),
        0.6,
        0.0,
        guns,
    )
}

/// A light on the water that could be a ship's: a searchlight that sweeps about
/// this way, from -Z, and a lamp under it.
#[derive(Component, Clone, Copy)]
pub(crate) struct Decoy(pub f32);

/// Puts a gunboat with its lamps lit into the frame `root`, which someone
/// else moves. It is under way, and its guns are manned.
pub(crate) fn man(commands: &mut Commands, server: &AssetServer, root: Entity) {
    let ship = Ship::Omd(1);
    let place = Transform::default();
    launch(
        commands,
        server,
        root,
        ship,
        ship.model(),
        place,
        1.0,
        0.0,
        Some(Trained(0.0)),
    );
}

#[derive(Resource)]
struct Rope(Handle<StandardMaterial>);

/// Ships along both sides of the pier, bows to the shore, and the lines that
/// hold them. Here -Z runs out along the pier.
fn moor(commands: &mut Commands, server: &AssetServer, root: Entity) -> Vec<Mesh> {
    // Place beside and along the pier, how far fore and aft its lines leave
    // it, and from how far off its middle and how high.
    let berths = [
        (Ship::Masaryk, (12.1, 53.0), ([15.0, 18.3], 1.95, 1.5)),
        (Ship::Omd(1), (-6.4, 46.0), ([8.6, 8.6], 0.9, 1.75)),
        (Ship::Omd(2), (-11.2, 69.5), ([8.6, 8.6], 0.9, 1.75)),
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
        for (end, reach) in [-1.0, 1.0].into_iter().zip(reach) {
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
/// far their bows are turned from it. `lead` is the big one among them.
fn line(lead: Ship) -> [(Ship, Vec3, f32); 3] {
    [
        (lead, Vec3::ZERO, FRAC_PI_2),
        (Ship::Omd(1), Vec3::new(-27.0, 0.0, -24.0), FRAC_PI_2 - 0.35),
        (Ship::Omd(2), Vec3::new(20.0, 0.0, -29.0), FRAC_PI_2 - 0.15),
    ]
}

/// Points along the hulls of that line: to the right, and toward the pier.
fn hulls(lead: Ship) -> Vec<Vec2> {
    (line(lead).into_iter())
        .flat_map(|(ship, at, turn)| {
            let half = ship.half();
            let ahead = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
            [-1.0, -0.5, 0.0, 0.5, 1.0].map(|share| {
                let point = at + ahead * half * share;
                Vec2::new(point.x, -point.z)
            })
        })
        .collect()
}

/// Where ships lie off the pier of `crossing`, and the way to it.
pub(crate) fn offing(crossing: &Spires) -> Option<(Vec2, Vec2)> {
    crossing.offing(&hulls(Ship::Masaryk), OFFING)
}

/// Where more ships lie, farther out in the deep than those of `offing`.
fn deep(crossing: &Spires) -> Option<(Vec2, Vec2)> {
    let (near, _) = offing(crossing)?;
    let (root, way) = crossing.pier()?;
    let off = near.distance(root + way * PIER_LONG);
    crossing.offing(&hulls(Ship::Monitor), (off + DEEPER.0, off + DEEPER.1))
}

/// Ships in line abreast of the pier with the gunboats as a screen, all guns
/// on it. Here -Z runs to the pier.
fn lie_off(commands: &mut Commands, server: &AssetServer, root: Entity, lead: Ship) {
    for (i, (ship, at, turn)) in line(lead).into_iter().enumerate() {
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
    let small = if ship.big() { 1.0 } else { 1.9 };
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
    let look = look.id();
    if ship == Ship::Masaryk {
        raft::stow(commands, server, hull, look);
    }
    look
}

/// Sets what differs between ships of one model, once it is there.
fn fit_out(
    ready: On<WorldInstanceReady>,
    ships: Query<(&Ship, Option<&Trained>, Has<Wrecked>)>,
    children: Query<&Children>,
    mut parts: Query<(&Name, &mut Transform)>,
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
        let Ok((name, mut place)) = parts.get_mut(part) else {
            continue;
        };
        if let Some(number) = name.strip_prefix("number-")
            && *ship != Ship::Omd(number.parse().unwrap_or(0))
        {
            commands.entity(part).insert(Visibility::Hidden);
        }
        let aft = name.ends_with("-aft");
        // Of a wreck only the forward guns lie trained.
        let trained = trained.filter(|_| !wrecked || !aft);
        if name.as_str() == "searchlight" {
            if wrecked {
                continue;
            }
            // Moored, it looks over the open water beside the pier.
            let home = trained.map_or(FRAC_PI_2, |trained| trained.0);
            lights::light(&mut commands, &lights, part, home);
            continue;
        }
        match name.as_str() {
            "turret-fore" | "turret-aft" | "gun-fore" | "gun-aft" | "mg-fore" | "mg-aft" => {
                let turn = trained.map_or(0.0, |trained| trained.0);
                place.rotation = Quat::from_rotation_y(turn);
                let mut table = Turntable::new(ready.entity, turn, aft);
                table.light = name.starts_with("mg");
                commands.entity(part).insert(table);
            }
            "guns-fore" | "guns-aft" | "barrel-fore" | "barrel-aft" => {
                if trained.is_some() {
                    place.rotation = Quat::from_rotation_x(RAISED);
                }
                let gun = Gun::new(ready.entity, *ship, aft, place.translation);
                commands.entity(part).insert(gun);
            }
            "mgs-fore" | "mgs-aft" => {
                commands.entity(part).insert(MachineGun::new(&MUZZLES));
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
