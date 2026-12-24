//! What weapons throw about that is solid: spent brass and shotgun hulls, and
//! chips of what was hit, which tumble to the ground and lie there a while.
//! Impacts and explosions start here with their sound; their fire, smoke and
//! dust are particles (`particles/recipes.rs`).

use bevy::prelude::*;

use super::projectile::ShotRng;
use crate::{
    assets::{asset_exists, model_material, model_mesh},
    audio::{Sfx, SoundCue},
    particles::{self, Burst as _},
    terrain::{PropKind, Terrain},
};
use mrow_core::state::AppState;

pub(super) use crate::particles::Surface;

/// What something is drawn with.
type Look = (Handle<Mesh>, Handle<StandardMaterial>);

/// Shared meshes and materials for rounds and effects.
#[derive(Resource, Debug)]
pub(crate) struct WeaponAssets {
    pub sphere: Handle<Mesh>,
    pub(super) chip: Handle<Mesh>,
    pub(super) brass_mesh: Handle<Mesh>,
    pub(super) hull_mesh: Handle<Mesh>,
    pub tracer: Handle<StandardMaterial>,
    pub tracer_bright: Handle<StandardMaterial>,
    pub shell_glow: Handle<StandardMaterial>,
    pub pellet: Handle<StandardMaterial>,
    /// A mortar shell and a bomblet, nose towards -Z.
    pub mortar_shell: Look,
    pub bomblet: Look,
    /// A mine lying on the ground, its middle 0.1 m up, and its lamp.
    pub mine: Look,
    pub mine_lamp: Look,
    pub(super) wood: Handle<StandardMaterial>,
    pub(super) stone: Handle<StandardMaterial>,
    pub(super) earth: Handle<StandardMaterial>,
    pub(super) brass: Handle<StandardMaterial>,
    pub(super) hull: Handle<StandardMaterial>,
}

fn glowing(color: Color, strength: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        emissive: LinearRgba::from(color) * strength,
        unlit: true,
        ..default()
    }
}

fn solid(color: Color, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: roughness,
        ..default()
    }
}

pub(super) fn setup_weapon_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let sphere = meshes.add(Sphere::new(1.0));
    let olive = materials.add(solid(Color::srgb(0.2, 0.24, 0.18), 0.7));
    let red = materials.add(glowing(Color::srgb(1.0, 0.16, 0.08), 12.0));
    // Mesh `mesh` of a model, or without it a ball stretched to `size`. Only
    // the first has the model's own material.
    let mut look = |name: &str, mesh: usize, material: &Handle<_>, size: Vec3| {
        let path = format!("weapons/{name}.glb");
        if !asset_exists(&path) {
            let ball = Mesh::from(Sphere::new(1.0)).scaled_by(size);
            return (meshes.add(ball), material.clone());
        }
        let material = match mesh {
            0 => model_material(&server, &path),
            _ => material.clone(),
        };
        (model_mesh(&server, &path, mesh), material)
    };
    let mortar_shell = look("mortar-shell", 0, &olive, Vec3::new(0.13, 0.13, 0.3));
    let bomblet = look("bomblet", 0, &olive, Vec3::new(0.12, 0.12, 0.1));
    let mine = look("mine", 0, &olive, Vec3::new(0.3, 0.1, 0.3));
    let mine_lamp = look("mine", 1, &red, Vec3::new(0.1, 0.14, 0.1));
    commands.insert_resource(WeaponAssets {
        sphere,
        mortar_shell,
        bomblet,
        mine,
        mine_lamp,
        chip: meshes.add(Cuboid::new(0.07, 0.05, 0.09)),
        brass_mesh: meshes.add(Cylinder::new(0.022, 0.11)),
        hull_mesh: meshes.add(Cylinder::new(0.035, 0.12)),
        tracer: materials.add(glowing(Color::srgb(1.0, 0.75, 0.35), 8.0)),
        tracer_bright: materials.add(glowing(Color::srgb(1.0, 0.3, 0.12), 25.0)),
        shell_glow: materials.add(glowing(Color::srgb(1.0, 0.6, 0.25), 15.0)),
        pellet: materials.add(glowing(Color::srgb(1.0, 0.85, 0.55), 6.0)),
        wood: materials.add(solid(Color::srgb(0.55, 0.38, 0.2), 0.9)),
        stone: materials.add(solid(Color::srgb(0.5, 0.5, 0.52), 0.9)),
        earth: materials.add(solid(Color::srgb(0.33, 0.25, 0.16), 1.0)),
        brass: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.65, 0.25),
            metallic: 0.9,
            perceptual_roughness: 0.3,
            ..default()
        }),
        hull: materials.add(solid(Color::srgb(0.7, 0.1, 0.08), 0.6)),
    });
}

impl From<PropKind> for Surface {
    fn from(kind: PropKind) -> Self {
        match kind {
            PropKind::Tree | PropKind::Fence | PropKind::Table => Self::Wood,
            PropKind::Rock | PropKind::Rail => Self::Stone,
            PropKind::Bale
            | PropKind::Haystack
            | PropKind::Potatoes
            | PropKind::Reeds
            | PropKind::Bush => Self::Ground,
            PropKind::Fixture(fixture) if fixture.wooden() => Self::Wood,
            PropKind::Structure(structure) if structure.wooden() => Self::Wood,
            PropKind::Fixture(_) | PropKind::Structure(_) => Self::Stone,
        }
    }
}

/// A casing or chip tumbling to the ground.
#[derive(Component, Debug)]
pub(super) struct Debris {
    velocity: Vec3,
    spin: Vec3,
    age: f32,
    life: f32,
    size: f32,
    /// Lies still, so the ground under it need not be looked up again.
    landed: bool,
}

fn throw(
    commands: &mut Commands,
    (mesh, material): (&Handle<Mesh>, &Handle<StandardMaterial>),
    origin: Vec3,
    velocity: Vec3,
    size: f32,
    life: f32,
) {
    commands.spawn((
        Name::new("Weapon debris"),
        Debris {
            velocity,
            spin: Vec3::new(velocity.z, velocity.x, velocity.y) * 5.0,
            age: 0.0,
            life,
            size,
            landed: false,
        },
        Transform::from_translation(origin).with_scale(Vec3::splat(size)),
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Where a round struck. `size` is about 1 for a machine gun round.
pub(super) fn impact(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    point: Vec3,
    normal: Vec3,
    surface: Surface,
    size: f32,
) {
    let (sfx, material, chips) = match surface {
        Surface::Wood => (Some(Sfx::HitWood), &assets.wood, 4.0),
        Surface::Stone => (Some(Sfx::HitRock), &assets.stone, 3.0),
        Surface::Ground => (Some(Sfx::HitDirt), &assets.earth, 2.0),
        Surface::Water => (Some(Sfx::Splash), &assets.earth, 0.0),
        Surface::Air => (None, &assets.earth, 0.0),
    };
    if let Some(sfx) = sfx {
        commands.write_message(SoundCue::at(sfx, point).gain((0.2 + 0.25 * size).min(0.8)));
    }
    commands.burst(move |p| particles::impact(p, point, normal, surface, size));
    for _ in 0..(chips * size.min(2.5)).round() as usize {
        let velocity = (normal * 2.0 + rng.jitter() * 2.5) * (2.0 + 2.0 * rng.next());
        let origin = point + normal * 0.05;
        let scale = 0.6 + size * 0.3;
        throw(
            commands,
            (&assets.chip, material),
            origin,
            velocity,
            scale,
            1.6,
        );
    }
}

/// A shell's burst, `radius` wide.
pub(crate) fn explosion(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    point: Vec3,
    normal: Vec3,
    radius: f32,
) {
    commands
        .write_message(SoundCue::at(Sfx::Explosion, point).gain((0.5 + radius * 0.12).min(1.0)));
    commands.burst(move |p| particles::explosion(p, point, normal, radius));
    for _ in 0..(radius * 2.5) as usize {
        let velocity = (normal * 1.5 + rng.jitter() * 2.0) * (4.0 + radius * rng.next());
        let origin = point + normal * 0.2;
        let size = 1.0 + 1.6 * rng.next();
        throw(
            commands,
            (&assets.chip, &assets.earth),
            origin,
            velocity,
            size,
            2.2,
        );
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum CasingKind {
    /// A machine gun's brass.
    Brass,
    /// A shotgun's red plastic hull.
    Hull,
}

/// A spent casing thrown out of the gun.
pub(super) fn casing(
    commands: &mut Commands,
    assets: &WeaponAssets,
    kind: CasingKind,
    origin: Vec3,
    velocity: Vec3,
) {
    let look = match kind {
        CasingKind::Brass => (&assets.brass_mesh, &assets.brass),
        CasingKind::Hull => (&assets.hull_mesh, &assets.hull),
    };
    throw(commands, look, origin, velocity, 1.0, 2.5);
}

pub(super) fn age_debris(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    mut debris: Query<(Entity, &mut Debris, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut piece, mut transform) in &mut debris {
        piece.age += dt;
        let t = piece.age / piece.life;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        if !piece.landed {
            piece.velocity.y -= 9.81 * dt;
            transform.translation += piece.velocity * dt;
            transform.rotate(Quat::from_scaled_axis(piece.spin * dt));
            let rest = terrain.height.floor(transform.translation) + 0.02;
            if transform.translation.y <= rest {
                transform.translation.y = rest;
                piece.landed = true;
            }
        }
        // Shrinks away at the very end.
        if t > 0.85 {
            transform.scale = Vec3::splat(piece.size * (1.0 - t) / 0.15);
        }
    }
}

/// Most pieces lying about at once. Past it the oldest are dropped.
const MOST: usize = 700;

pub(super) fn cull_debris(mut commands: Commands, debris: Query<(Entity, &Debris)>) {
    let count = debris.iter().len();
    if count <= MOST {
        return;
    }
    let mut ages: Vec<(Entity, f32)> = debris
        .iter()
        .map(|(entity, piece)| (entity, piece.age / piece.life))
        .collect();
    // Only the oldest need finding, not the whole order.
    let excess = count - MOST;
    ages.select_nth_unstable_by(excess - 1, |a, b| b.1.total_cmp(&a.1));
    for (entity, _) in ages.into_iter().take(excess) {
        commands.entity(entity).despawn();
    }
}
