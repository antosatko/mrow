//! Short-lived weapon effects: muzzle flashes, smoke and steam, spent brass
//! and shotgun hulls, impacts (a flash, chips of wood, stone or earth, and
//! dust or spray, by what was hit), railgun beams and their arcing sparks,
//! and explosions. All are plain meshes that grow, shrink, or fall until
//! their time is up.

use bevy::prelude::*;

use super::projectile::ShotRng;
use crate::{
    audio::{Sfx, SoundCue},
    terrain::{PropKind, Terrain},
};
use mrow_core::state::AppState;

/// Shared meshes and materials for rounds and effects.
#[derive(Resource, Debug)]
pub(super) struct WeaponAssets {
    pub sphere: Handle<Mesh>,
    /// A unit cylinder along Y, for beams.
    pub(super) cylinder: Handle<Mesh>,
    pub(super) chip: Handle<Mesh>,
    pub(super) brass_mesh: Handle<Mesh>,
    pub(super) hull_mesh: Handle<Mesh>,
    pub tracer: Handle<StandardMaterial>,
    pub tracer_bright: Handle<StandardMaterial>,
    pub shell_glow: Handle<StandardMaterial>,
    pub pellet: Handle<StandardMaterial>,
    pub mortar_shell: Handle<StandardMaterial>,
    pub(super) flash: Handle<StandardMaterial>,
    pub(super) smoke: Handle<StandardMaterial>,
    pub(super) steam: Handle<StandardMaterial>,
    pub(super) dust: Handle<StandardMaterial>,
    pub(super) spray: Handle<StandardMaterial>,
    pub(super) beam_core: Handle<StandardMaterial>,
    pub(super) beam_glow: Handle<StandardMaterial>,
    pub(super) fire: Handle<StandardMaterial>,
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

fn haze(color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        alpha_mode: AlphaMode::Blend,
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
) {
    let mut fire = glowing(Color::srgb(1.0, 0.55, 0.15), 6.0);
    fire.alpha_mode = AlphaMode::Add;
    let mut beam_glow = glowing(Color::srgb(0.3, 0.7, 1.0), 6.0);
    beam_glow.alpha_mode = AlphaMode::Add;
    commands.insert_resource(WeaponAssets {
        sphere: meshes.add(Sphere::new(1.0)),
        cylinder: meshes.add(Cylinder::new(1.0, 1.0)),
        chip: meshes.add(Cuboid::new(0.07, 0.05, 0.09)),
        brass_mesh: meshes.add(Cylinder::new(0.022, 0.11)),
        hull_mesh: meshes.add(Cylinder::new(0.035, 0.12)),
        tracer: materials.add(glowing(Color::srgb(1.0, 0.75, 0.35), 8.0)),
        tracer_bright: materials.add(glowing(Color::srgb(1.0, 0.3, 0.12), 25.0)),
        shell_glow: materials.add(glowing(Color::srgb(1.0, 0.6, 0.25), 15.0)),
        pellet: materials.add(glowing(Color::srgb(1.0, 0.85, 0.55), 6.0)),
        mortar_shell: materials.add(solid(Color::srgb(0.2, 0.24, 0.18), 0.7)),
        flash: materials.add(glowing(Color::srgb(1.0, 0.85, 0.45), 18.0)),
        smoke: materials.add(haze(Color::srgba(0.5, 0.48, 0.45, 0.5))),
        steam: materials.add(haze(Color::srgba(0.92, 0.92, 0.95, 0.4))),
        dust: materials.add(haze(Color::srgba(0.48, 0.4, 0.3, 0.55))),
        spray: materials.add(haze(Color::srgba(0.85, 0.92, 1.0, 0.6))),
        beam_core: materials.add(glowing(Color::srgb(0.9, 0.97, 1.0), 40.0)),
        beam_glow: materials.add(beam_glow),
        fire: materials.add(fire),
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

/// What a round struck, which decides its impact's chips and dust.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Ground,
    Wood,
    Stone,
    Water,
    /// Burst in the air.
    Air,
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
            PropKind::Fixture(_) => Self::Stone,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum FxKind {
    /// Pops to full size at once and shrinks away.
    Flash,
    /// Grows while drifting with `velocity`.
    Puff { velocity: Vec3 },
    /// Thins out along its length.
    Beam,
    /// A casing or chip tumbling to the ground.
    Debris {
        velocity: Vec3,
        spin: Vec3,
        /// Lies still, so the ground under it need not be looked up again.
        landed: bool,
    },
    /// Swells from a fifth of its size to full, thinning at the end.
    Swell,
}

#[derive(Component, Debug)]
pub(super) struct Fx {
    kind: FxKind,
    age: f32,
    life: f32,
    /// Scale at the start.
    size: Vec3,
}

pub(super) fn spawn_fx(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    transform: Transform,
    kind: FxKind,
    life: f32,
) {
    commands.spawn((
        Name::new("Weapon effect"),
        Fx {
            kind,
            age: 0.0,
            life,
            size: transform.scale,
        },
        transform,
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// A flash at the muzzle, stretched along the barrel, with a wider burst
/// around it.
pub(super) fn muzzle_flash(
    commands: &mut Commands,
    assets: &WeaponAssets,
    origin: Vec3,
    forward: Vec3,
    size: f32,
) {
    let life = 0.05 + size * 0.03;
    let cone = Transform::from_translation(origin + forward * size * 0.6)
        .looking_to(forward, Vec3::Y)
        .with_scale(Vec3::new(size * 0.35, size * 0.35, size * 1.2));
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.flash,
        cone,
        FxKind::Flash,
        life,
    );
    let burst = Transform::from_translation(origin + forward * size * 0.15)
        .with_scale(Vec3::splat(size * 0.45));
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.fire,
        burst,
        FxKind::Flash,
        life * 0.8,
    );
}

pub(super) fn puff(
    commands: &mut Commands,
    material: &Handle<StandardMaterial>,
    assets: &WeaponAssets,
    origin: Vec3,
    velocity: Vec3,
    size: f32,
    life: f32,
) {
    spawn_fx(
        commands,
        &assets.sphere,
        material,
        Transform::from_translation(origin).with_scale(Vec3::splat(size * 0.4)),
        FxKind::Puff { velocity },
        life,
    );
}

/// A puff of gun smoke drifting with `velocity`.
pub(super) fn smoke(
    commands: &mut Commands,
    assets: &WeaponAssets,
    origin: Vec3,
    velocity: Vec3,
    size: f32,
    life: f32,
) {
    puff(
        commands,
        &assets.smoke,
        assets,
        origin,
        velocity,
        size,
        life,
    );
}

/// White steam rising from overheated barrels.
pub(super) fn steam(commands: &mut Commands, assets: &WeaponAssets, origin: Vec3, drift: Vec3) {
    puff(
        commands,
        &assets.steam,
        assets,
        origin,
        Vec3::Y * 1.5 + drift,
        0.35,
        1.0,
    );
}

/// A crackling arc of electricity near the railgun's coils.
pub(super) fn arc_spark(commands: &mut Commands, assets: &WeaponAssets, point: Vec3, size: f32) {
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.beam_core,
        Transform::from_translation(point).with_scale(Vec3::splat(size)),
        FxKind::Flash,
        0.05,
    );
}

fn chip(
    commands: &mut Commands,
    assets: &WeaponAssets,
    material: &Handle<StandardMaterial>,
    origin: Vec3,
    velocity: Vec3,
    scale: f32,
) {
    let spin = Vec3::new(velocity.z, velocity.x, velocity.y) * 5.0;
    spawn_fx(
        commands,
        &assets.chip,
        material,
        Transform::from_translation(origin).with_scale(Vec3::splat(scale)),
        FxKind::Debris {
            velocity,
            spin,
            landed: false,
        },
        1.6,
    );
}

/// Where a round struck: a flash, chips thrown off the surface, and dust,
/// splinters, or spray by what it hit. `size` is about 1 for a machine gun
/// round.
pub(super) fn impact(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    point: Vec3,
    normal: Vec3,
    surface: Surface,
    size: f32,
) {
    let sound = match surface {
        Surface::Wood => Some(Sfx::HitWood),
        Surface::Stone => Some(Sfx::HitRock),
        Surface::Ground => Some(Sfx::HitDirt),
        Surface::Water => Some(Sfx::Splash),
        Surface::Air => None,
    };
    if let Some(sfx) = sound {
        commands.write_message(SoundCue::at(sfx, point).gain((0.2 + 0.25 * size).min(0.8)));
    }
    let flash =
        Transform::from_translation(point + normal * 0.05).with_scale(Vec3::splat(0.18 * size));
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.flash,
        flash,
        FxKind::Flash,
        0.07,
    );
    let (material, haze, chips) = match surface {
        Surface::Ground => (&assets.earth, &assets.dust, 3),
        Surface::Wood => (&assets.wood, &assets.dust, 5),
        Surface::Stone => (&assets.stone, &assets.dust, 4),
        Surface::Water => (&assets.spray, &assets.spray, 0),
        Surface::Air => return,
    };
    let chips = (chips as f32 * size.min(2.5)).round() as usize;
    for _ in 0..chips {
        let velocity = (normal * 2.0 + rng.jitter() * 2.5) * (2.0 + 2.0 * rng.next());
        chip(
            commands,
            assets,
            material,
            point + normal * 0.05,
            velocity,
            0.6 + size * 0.3,
        );
    }
    let rise = if surface == Surface::Water { 3.0 } else { 1.2 };
    puff(
        commands,
        haze,
        assets,
        point + normal * 0.1,
        normal * rise + rng.jitter(),
        0.5 * size,
        0.6 + 0.2 * size,
    );
}

/// A fireball, a ring of dust and earth thrown out, and a column of smoke.
pub(super) fn explosion(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    point: Vec3,
    normal: Vec3,
    radius: f32,
) {
    commands
        .write_message(SoundCue::at(Sfx::Explosion, point).gain((0.5 + radius * 0.12).min(1.0)));
    let fireball = Transform::from_translation(point).with_scale(Vec3::splat(radius * 0.8));
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.fire,
        fireball,
        FxKind::Flash,
        0.35,
    );
    let core = Transform::from_translation(point).with_scale(Vec3::splat(radius * 0.4));
    spawn_fx(
        commands,
        &assets.sphere,
        &assets.flash,
        core,
        FxKind::Flash,
        0.15,
    );
    for index in 0..6 {
        let lean = Vec3::new((index as f32 * 2.4).sin(), 0.0, (index as f32 * 2.4).cos());
        let velocity = normal * (2.0 + index as f32 * 0.7) + lean * 2.0;
        smoke(
            commands,
            assets,
            point + lean * radius * 0.25,
            velocity,
            radius * 0.6,
            2.5 + index as f32 * 0.3,
        );
        puff(
            commands,
            &assets.dust,
            assets,
            point,
            lean * radius * 1.5 + normal,
            radius * 0.4,
            1.2,
        );
    }
    let chips = (radius * 3.0) as usize;
    for _ in 0..chips {
        let velocity = (normal * 1.5 + rng.jitter() * 2.0) * (4.0 + radius * rng.next());
        chip(
            commands,
            assets,
            &assets.earth,
            point + normal * 0.2,
            velocity,
            1.5,
        );
    }
}

/// A railgun beam from `from` to `to`: a white-hot core in a blue glow,
/// with ionised haze left along it.
pub(super) fn beam(
    commands: &mut Commands,
    assets: &WeaponAssets,
    rng: &mut ShotRng,
    from: Vec3,
    to: Vec3,
    power: f32,
) {
    let length = from.distance(to);
    let direction = (to - from).normalize_or(Vec3::NEG_Z);
    let along = Transform::from_translation((from + to) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, direction));
    let core = 0.04 + 0.06 * power;
    let glow = 0.15 + 0.35 * power;
    spawn_fx(
        commands,
        &assets.cylinder,
        &assets.beam_core,
        along.with_scale(Vec3::new(core, length, core)),
        FxKind::Beam,
        0.5,
    );
    spawn_fx(
        commands,
        &assets.cylinder,
        &assets.beam_glow,
        along.with_scale(Vec3::new(glow, length, glow)),
        FxKind::Beam,
        0.8,
    );
    let mut distance = 2.0;
    while distance < length {
        let point = from + direction * distance;
        puff(
            commands,
            &assets.steam,
            assets,
            point,
            rng.jitter() * 0.8 + Vec3::Y * 0.4,
            0.4 + 0.5 * power,
            1.0 + rng.next(),
        );
        distance += 6.0 + rng.next() * 4.0;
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
    let (mesh, material) = match kind {
        CasingKind::Brass => (&assets.brass_mesh, &assets.brass),
        CasingKind::Hull => (&assets.hull_mesh, &assets.hull),
    };
    let spin = Vec3::new(velocity.z, velocity.x, velocity.y) * 6.0;
    spawn_fx(
        commands,
        mesh,
        material,
        Transform::from_translation(origin),
        FxKind::Debris {
            velocity,
            spin,
            landed: false,
        },
        2.5,
    );
}

pub(super) fn age_effects(
    mut commands: Commands,
    time: Res<Time>,
    terrain: Res<Terrain>,
    mut effects: Query<(Entity, &mut Fx, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut fx, mut transform) in &mut effects {
        fx.age += dt;
        let t = fx.age / fx.life;
        if t >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        match fx.kind {
            FxKind::Flash => transform.scale = fx.size * (1.0 - t * t),
            FxKind::Puff { velocity } => {
                transform.translation += velocity * dt * (1.0 - t);
                // Grows fast, then thins out toward the end.
                transform.scale = fx.size * (1.0 + 2.5 * t.sqrt()) * (1.0 - t * t * t);
            }
            FxKind::Swell => {
                let grow = 0.2 + 0.8 * t.sqrt();
                let thin = 1.0 - t * t;
                transform.scale = Vec3::new(fx.size.x * grow, fx.size.y * thin, fx.size.z * grow);
            }
            FxKind::Beam => {
                let thin = (1.0 - t) * (1.0 - t);
                transform.scale = Vec3::new(fx.size.x * thin, fx.size.y, fx.size.z * thin);
            }
            FxKind::Debris {
                velocity,
                spin,
                landed,
            } => {
                let at = transform.translation;
                let rest = (!landed).then(|| terrain.height.floor(at) + 0.02);
                if let Some(rest) = rest
                    && at.y > rest
                {
                    let velocity = velocity - Vec3::Y * 9.81 * fx.age;
                    transform.translation += velocity * dt;
                    transform.rotate(Quat::from_scaled_axis(spin * dt));
                } else if let Some(rest) = rest {
                    transform.translation.y = rest;
                    fx.kind = FxKind::Debris {
                        velocity,
                        spin,
                        landed: true,
                    };
                }
                // Shrinks away at the very end.
                if t > 0.85 {
                    transform.scale = fx.size * ((1.0 - t) / 0.15);
                }
            }
        }
    }
}

/// Most weapon effects alive at once. Past it the oldest are dropped.
const MAX_EFFECTS: usize = 1800;

pub(super) fn cull_effects(mut commands: Commands, effects: Query<(Entity, &Fx)>) {
    let count = effects.iter().len();
    if count <= MAX_EFFECTS {
        return;
    }
    // Oldest by share of life spent, so long smoke does not crowd out
    // fresh flashes.
    let mut ages: Vec<(Entity, f32)> = effects
        .iter()
        .map(|(entity, fx)| (entity, fx.age / fx.life))
        .collect();
    // Only the oldest need finding, not the whole order.
    let excess = count - MAX_EFFECTS;
    ages.select_nth_unstable_by(excess - 1, |a, b| b.1.total_cmp(&a.1));
    for (entity, _) in ages.into_iter().take(excess) {
        commands.entity(entity).despawn();
    }
}
