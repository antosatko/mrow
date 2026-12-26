//! What a car put together from parts looks like: the meshes of its
//! `CarLook`, changed one by one as other parts are fitted, and their paint
//! (`paint.wesl`). Used for the car being driven and the one in menus.

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use super::{Car, visual::wheel_pose};
use crate::{
    assets::{asset_exists, model_material, model_mesh},
    parts::{CustomCar, Finish, Paint, PartSlot, Pattern},
    vehicle::{VehicleBuild, VehicleModel},
};

const PAINT: &str = "embedded://mrow_gameplay/car/paint.wesl";

pub(super) type PaintMaterial = ExtendedMaterial<StandardMaterial, PaintExtension>;

/// The player's paint over a part's own baked material.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(super) struct PaintExtension {
    #[uniform(100)]
    coat: Coat,
}

#[derive(ShaderType, Clone, Copy, Debug, PartialEq)]
struct Coat {
    color: LinearRgba,
    second: LinearRgba,
    /// Where the part stands on the car, so that patterns run on.
    offset: Vec3,
    pattern: u32,
    finish: u32,
}

impl Coat {
    fn new(paint: Paint, slot: PartSlot, offset: Vec3) -> Self {
        let linear = |[red, green, blue]: [u8; 3]| Color::srgb_u8(red, green, blue).to_linear();
        let pattern = if slot.patterned() {
            paint.pattern
        } else {
            Pattern::Plain
        };
        Self {
            color: linear(paint.color),
            second: linear(paint.second),
            offset,
            pattern: pattern as u32,
            finish: paint.finish as u32,
        }
    }
}

impl MaterialExtension for PaintExtension {
    fn fragment_shader() -> ShaderRef {
        PAINT.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        PAINT.into()
    }
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "paint.wesl");
    #[cfg(feature = "raytracing")]
    crate::graphics::rays_see(app, |paint: &PaintExtension| {
        // As in `paint.wesl`.
        const NEUTRAL: f32 = 0.604;
        paint.coat.color * (1.0 / NEUTRAL)
    });
    app.add_plugins(MaterialPlugin::<PaintMaterial>::default())
        .add_systems(
            PostUpdate,
            (dress, coat, repaint, drop_old)
                .chain()
                .in_set(Dressing)
                .before(TransformSystems::Propagate),
        );
}

/// Hanging parts on cars, and painting them.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Dressing;

/// What the car it is on should look like.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(super) struct CarLook {
    pub car: CustomCar,
    /// What its wheels hang on, in the order of `CarTuning::wheel_mounts`.
    wheels: [Entity; 4],
}

impl CarLook {
    pub fn new(car: CustomCar, wheels: [Entity; 4]) -> Self {
        Self { car, wheels }
    }
}

/// One mesh of a fitted part.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct PartMesh {
    /// The car with the `CarLook`.
    car: Entity,
    slot: PartSlot,
    /// Place in `PartSlot::parts`.
    index: usize,
    at: Vec3,
}

/// A mesh the player's paint covers, waiting for the part's own material.
#[derive(Component, Debug)]
struct Unpainted(Handle<StandardMaterial>);

/// A mesh of a part no longer fitted. It stays until the new one shows, so
/// the car never has a hole.
#[derive(Component, Debug)]
struct Old;

/// Keeps the driven car looking like its build.
pub(super) fn follow_build(build: Res<VehicleBuild>, mut cars: Query<&mut CarLook, With<Car>>) {
    let Some(custom) = build.custom else {
        return;
    };
    for mut look in &mut cars {
        if look.car != custom {
            look.car = custom;
        }
    }
}

/// Where a part's meshes hang on the car.
fn place(car: &CustomCar, slot: PartSlot) -> Vec3 {
    match slot {
        PartSlot::Wing => car.wing_mount(),
        _ => Vec3::ZERO,
    }
}

fn dress(
    mut commands: Commands,
    looks: Query<(Entity, &CarLook), Changed<CarLook>>,
    parts: Query<(Entity, &PartMesh), Without<Old>>,
    server: Res<AssetServer>,
) {
    for (car, look) in &looks {
        for slot in PartSlot::ALL {
            let wanted = PartMesh {
                car,
                slot,
                index: look.car.index(slot),
                at: place(&look.car, slot),
            };
            let mut fitted = false;
            for (entity, part) in &parts {
                if *part == wanted {
                    fitted = true;
                } else if part.car == car && part.slot == slot {
                    commands.entity(entity).insert(Old);
                }
            }
            let spec = look.car.part(slot);
            let path = format!("parts/{}-{}.glb", slot.key(), spec.key);
            if fitted || !spec.model || !asset_exists(&path) {
                continue;
            }
            let baked = model_material(&server, &path);
            let [paint, trim] = [0, 1].map(|mesh| model_mesh(&server, &path, mesh));
            let mut hang = |parent: Entity, at: Transform| {
                let painted = commands
                    .spawn((Mesh3d(paint.clone()), at, wanted, ChildOf(parent)))
                    .id();
                if slot.painted() {
                    commands.entity(painted).insert(Unpainted(baked.clone()));
                } else {
                    commands
                        .entity(painted)
                        .insert(MeshMaterial3d(baked.clone()));
                }
                commands.spawn((
                    Mesh3d(trim.clone()),
                    MeshMaterial3d(baked.clone()),
                    at,
                    wanted,
                    ChildOf(parent),
                ));
            };
            if matches!(slot, PartSlot::Rims | PartSlot::Tyres) {
                let tuning = VehicleBuild::stock(VehicleModel::Hatchback).tuning();
                for (wheel, mount) in look.wheels.into_iter().zip(tuning.wheel_mounts()) {
                    hang(wheel, wheel_pose(mount, tuning.wheel_radius));
                }
            } else {
                hang(car, Transform::from_translation(wanted.at));
            }
        }
    }
}

/// Paints parts once their own material is in.
fn coat(
    mut commands: Commands,
    waiting: Query<(Entity, &PartMesh, &Unpainted)>,
    looks: Query<&CarLook>,
    baked: Res<Assets<StandardMaterial>>,
    mut paints: ResMut<Assets<PaintMaterial>>,
) {
    for (entity, part, unpainted) in &waiting {
        let (Some(baked), Ok(look)) = (baked.get(&unpainted.0), looks.get(part.car)) else {
            continue;
        };
        let material = paints.add(PaintMaterial {
            base: baked.clone(),
            extension: PaintExtension {
                coat: Coat::new(look.car.paint(part.slot), part.slot, part.at),
            },
        });
        commands
            .entity(entity)
            .insert(MeshMaterial3d(material))
            .remove::<Unpainted>();
    }
}

/// Gives painted parts the paint their car now has.
fn repaint(
    looks: Query<&CarLook, Changed<CarLook>>,
    painted: Query<(&PartMesh, &MeshMaterial3d<PaintMaterial>), Without<Old>>,
    mut paints: ResMut<Assets<PaintMaterial>>,
) {
    if looks.is_empty() {
        return;
    }
    for (part, material) in &painted {
        let Ok(look) = looks.get(part.car) else {
            continue;
        };
        let coat = Coat::new(look.car.paint(part.slot), part.slot, part.at);
        if (paints.get(&material.0)).is_some_and(|paint| paint.extension.coat != coat)
            && let Some(mut paint) = paints.get_mut(&material.0)
        {
            paint.extension.coat = coat;
        }
    }
}

/// Takes old parts off once what replaces them has loaded, or at once where
/// nothing does.
fn drop_old(
    mut commands: Commands,
    old: Query<(Entity, &PartMesh), With<Old>>,
    new: Query<(&PartMesh, &Mesh3d, Has<Unpainted>), Without<Old>>,
    meshes: Res<Assets<Mesh>>,
) {
    for (entity, part) in &old {
        let mut replacing = new
            .iter()
            .filter(|(new, ..)| new.car == part.car && new.slot == part.slot);
        if replacing.all(|(_, mesh, unpainted)| !unpainted && meshes.contains(&mesh.0)) {
            commands.entity(entity).despawn();
        }
    }
}

// The shader numbers them.
const _: () = assert!(Finish::Worn as u32 == 3 && Pattern::Hazard as u32 == 7);
