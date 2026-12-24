//! The harpoon gun at the end of an earth pier: the player mans it, turns
//! and tilts it with the mouse, and shoots irons that trail their line, bite
//! into ships and rock, hurt those that fight (`bosses::Plated`), reel in what
//! can be hauled (`Haul`), and sink in the sea.

use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use mrow_core::state::AppState;

use crate::{
    audio::{Drone, Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    camera::{CameraShake, GameplayCamera, LOOK_SENSITIVITY},
    controls::{ActionInput, InputAction},
    layers::GameLayer,
    particles::{self, Burst, Surface},
    settings::PlayerSettings,
    ships::{ShipPart, hanging_line},
    terrain::WATER_LEVEL,
    ui_stack::UiStack,
};

const MODEL: &str = "props/harpoon.glb";
/// Height of the trunnions, which everything turns and tilts about
/// (`tools/blender_harpoon.py`); the muzzle and the iron's point, ahead of
/// them along +Z.
const TRUNNION: f32 = 1.72;
const MUZZLE: f32 = 1.05;
const POINT: f32 = 2.34;
/// Where the line leaves the pan under the muzzle, and the shackle on the
/// iron it runs to.
const PAN: Vec3 = Vec3::new(0.0, -0.2, 0.9);
const SHACKLE: Vec3 = Vec3::new(0.0, -0.1, 1.165);
/// How far to each side it turns, and how far down and up it tilts.
const SIDE: f32 = 1.75;
const TILT: (f32, f32) = (-0.16, 0.62);
/// How fast its weight follows the hand, per second.
const HEAVE: f32 = 7.0;
/// Seconds to load another iron.
const LOAD: f32 = 4.0;
/// The iron's speed, m/s, how fast it falls, m/s², and how deep it bites.
const SPEED: f32 = 130.0;
const FALL: f32 = 7.0;
const BITE: f32 = 0.5;
/// What one does to a ship that fights.
const DAMAGE: f32 = 260.0;
/// How fast a haul is reeled in (m/s), and how near the gun it is in.
const REEL: f32 = 11.0;
const LANDS: f32 = 12.0;
/// Seconds an iron flies at most, and how many stay where they struck.
const FLIGHT: f32 = 9.0;
const LEFT: usize = 12;
/// Where the eye is from the trunnions, and how far aiming magnifies.
const EYE: Vec3 = Vec3::new(0.0, 0.62, -2.7);
const ZOOM: f32 = 3.0;

/// The gun the player mans, if any. The car stands idle meanwhile.
#[derive(Resource, Debug, Default)]
pub(crate) struct Manning(pub Option<Entity>);

/// Run condition: the player mans a harpoon gun.
pub(crate) fn manned(manning: Res<Manning>) -> bool {
    manning.0.is_some()
}

#[derive(Component)]
pub(super) struct HarpoonGun {
    /// Where the hand points it, and where it points: turned left and
    /// tilted up, in radians.
    wanted: Vec2,
    at: Vec2,
    /// Seconds until it is loaded.
    loading: f32,
    zoom: f32,
    parts: Option<Parts>,
    /// The last iron shot and its line, while that holds.
    line: Option<(Entity, Entity)>,
}

#[derive(Clone, Copy)]
struct Parts {
    mount: Entity,
    gun: Entity,
    iron: Entity,
}

/// Something afloat that an iron can take hold of and the gun reel in, such
/// as the wrecks' chest.
#[derive(Component, Debug, Default)]
pub(crate) struct Haul {
    /// Whether it has come up to the gun.
    pub landed: bool,
}

/// An iron in flight or stuck. Its point is `POINT` along its +Z.
#[derive(Component)]
pub(super) struct Iron {
    velocity: Vec3,
    age: f32,
    state: State,
    /// The haul it holds.
    caught: Option<Entity>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Flying,
    Stuck,
    Sinking,
}

impl HarpoonGun {
    fn aim(&self) -> Quat {
        Quat::from_rotation_y(self.at.x) * Quat::from_rotation_x(-self.at.y)
    }

    /// The frame of the barrel in the world, about the trunnions.
    fn barrel(&self, place: &Transform) -> Transform {
        Transform::from_translation(place.translation + Vec3::Y * TRUNNION)
            .with_rotation(place.rotation * self.aim())
    }
}

pub(super) fn build(commands: &mut Commands, server: &AssetServer, place: Transform) -> Entity {
    let root = commands
        .spawn((
            Name::new("Harpoon gun"),
            HarpoonGun {
                wanted: Vec2::ZERO,
                at: Vec2::ZERO,
                loading: 0.0,
                zoom: 0.0,
                parts: None,
                line: None,
            },
            place,
            Visibility::default(),
            RigidBody::Static,
            Collider::compound(vec![
                (
                    Vec3::Y * 0.26,
                    Quat::IDENTITY,
                    Collider::cylinder(1.3, 0.55),
                ),
                (Vec3::Y * 1.1, Quat::IDENTITY, Collider::cylinder(0.4, 1.4)),
            ]),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    commands
        .spawn((
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(MODEL))),
            Transform::default(),
            ChildOf(root),
        ))
        .observe(fit_out);
    root
}

fn fit_out(
    ready: On<WorldInstanceReady>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut guns: Query<&mut HarpoonGun>,
) {
    let Ok(mut gun) = (parents.get(ready.entity)).and_then(|root| guns.get_mut(root.parent()))
    else {
        return;
    };
    let named = |wanted: &str| {
        (children.iter_descendants(ready.entity))
            .find(|part| names.get(*part).is_ok_and(|name| name.as_str() == wanted))
    };
    gun.parts = (|| {
        Some(Parts {
            mount: named("mount")?,
            gun: named("gun")?,
            iron: named("harpoon")?,
        })
    })();
    if gun.parts.is_none() {
        warn!("{MODEL} lacks a part");
    }
}

/// Points the manned gun by the mouse, and moves every gun's parts.
#[allow(clippy::too_many_arguments)]
pub(super) fn aim(
    time: Res<Time>,
    input: ActionInput,
    ui: Res<UiStack>,
    motion: Res<AccumulatedMouseMotion>,
    settings: Res<PlayerSettings>,
    manning: Res<Manning>,
    mut guns: Query<(Entity, &mut HarpoonGun)>,
    mut places: Query<&mut Transform>,
    mut shown: Query<&mut Visibility>,
    // Whether the aim key was down, and whether the gun aims.
    mut sight: Local<(bool, bool)>,
) {
    if !ui.is_empty() {
        return;
    }
    let held = input.manned(InputAction::Aim);
    *sight = match (settings.aim_toggle, manning.0) {
        (_, None) => (held, false),
        (true, Some(_)) => (held, sight.1 != (held && !sight.0)),
        (false, Some(_)) => (held, held),
    };
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (entity, mut gun) in &mut guns {
        gun.loading = (gun.loading - dt).max(0.0);
        let manned = manning.0 == Some(entity);
        let zoomed = manned && sight.1;
        gun.zoom += (f32::from(u8::from(zoomed)) - gun.zoom) * ease(12.0);
        if manned {
            let turn =
                (motion.delta + input.look(dt)) * LOOK_SENSITIVITY * settings.mouse_sensitivity
                    / 1.0_f32.lerp(ZOOM, gun.zoom);
            gun.wanted.x = (gun.wanted.x - turn.x).clamp(-SIDE, SIDE);
            gun.wanted.y = (gun.wanted.y - turn.y).clamp(TILT.0, TILT.1);
        }
        let step = (gun.wanted - gun.at) * ease(HEAVE);
        gun.at += step;
        let Some(parts) = gun.parts else {
            continue;
        };
        let turned = Quat::from_rotation_y(gun.at.x);
        for (part, rotation) in [
            (parts.mount, turned),
            (parts.gun, gun.aim()),
            (parts.iron, gun.aim()),
        ] {
            if let Ok(mut place) = places.get_mut(part) {
                place.set_if_neq(place.with_rotation(rotation));
            }
        }
        if let Ok(mut iron) = shown.get_mut(parts.iron) {
            iron.set_if_neq(if gun.loading > 0.0 {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
    }
}

/// Shoots the loaded iron of the manned gun.
#[allow(clippy::too_many_arguments)]
pub(super) fn fire(
    input: ActionInput,
    ui: Res<UiStack>,
    manning: Res<Manning>,
    mut guns: Query<(&mut HarpoonGun, &Transform)>,
    children: Query<&Children>,
    looks: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    irons: Query<(Entity, &Iron)>,
    mut shake: ResMut<CameraShake>,
    mut cues: MessageWriter<SoundCue>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    if !ui.is_empty() || !input.manned_now(InputAction::FireMain) {
        return;
    }
    let Some((mut gun, place)) = manning.0.and_then(|gun| guns.get_mut(gun).ok()) else {
        return;
    };
    let Some(parts) = gun.parts.filter(|_| gun.loading <= 0.0) else {
        return;
    };
    gun.loading = LOAD;
    let barrel = gun.barrel(place);
    let ahead = barrel.rotation * Vec3::Z;
    let iron = commands
        .spawn((
            Name::new("Harpoon"),
            Iron {
                velocity: ahead * SPEED,
                age: 0.0,
                state: State::Flying,
                caught: None,
            },
            barrel,
            Visibility::default(),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    for (mesh, look) in (std::iter::once(parts.iron))
        .chain(children.iter_descendants(parts.iron))
        .filter_map(|part| looks.get(part).ok())
    {
        commands.spawn((
            mesh.clone(),
            look.clone(),
            Transform::default(),
            ChildOf(iron),
        ));
    }
    if let Some((_, line)) = gun.line.take() {
        commands.entity(line).try_despawn();
    }
    let line = commands
        .spawn((
            Name::new("Harpoon line"),
            Mesh3d(meshes.add(hanging_line(
                barrel.translation,
                barrel.translation + ahead,
                0.0,
            ))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.16, 0.11),
                perceptual_roughness: 1.0,
                ..default()
            })),
            // Its mesh is made anew as it runs out.
            bevy::camera::visibility::NoFrustumCulling,
            Transform::default(),
            DespawnOnExit::<AppState>(AppState::InGame),
        ))
        .id();
    gun.line = Some((iron, line));
    // The oldest iron goes when too many are about.
    if irons.iter().len() >= LEFT
        && let Some((oldest, _)) = (irons.iter()).max_by(|a, b| a.1.age.total_cmp(&b.1.age))
    {
        commands.entity(oldest).try_despawn();
    }
    let muzzle = barrel.translation + ahead * MUZZLE;
    commands.burst(move |p| {
        // Little of either: the eye is right behind the muzzle, and has to
        // follow the iron.
        particles::muzzle_flash(p, muzzle, ahead, 0.6);
        particles::gun_smoke(p, muzzle, ahead, 0.45);
    });
    cues.write(SoundCue::at(Sfx::Cannon, muzzle).gain(0.9));
    shake.add(0.45);
}

/// Moves irons, until they strike or go under.
pub(super) fn fly(
    time: Res<Time>,
    spatial: SpatialQuery,
    ships: Query<(), With<ShipPart>>,
    (bodies, plated): (Query<&ColliderOf>, Query<(), With<Plated>>),
    hauls: Query<(), With<Haul>>,
    mut damage: MessageWriter<PlatedDamage>,
    mut irons: Query<(Entity, &mut Iron, &mut Transform)>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let filter = SpatialQueryFilter::from_mask([GameLayer::Ground, GameLayer::Prop]);
    for (entity, mut iron, mut place) in &mut irons {
        iron.age += dt;
        match iron.state {
            State::Stuck => continue,
            State::Sinking => {
                iron.velocity *= (-3.0 * dt).exp();
                iron.velocity.y -= 2.0 * dt;
                place.translation += iron.velocity * dt;
                if iron.age > FLIGHT + 3.0 || place.translation.y < WATER_LEVEL - 6.0 {
                    commands.entity(entity).try_despawn();
                }
                continue;
            }
            State::Flying => {}
        }
        iron.velocity.y -= FALL * dt;
        let ahead = iron.velocity.normalize_or(Vec3::Z);
        let tip = place.translation + place.rotation * Vec3::Z * POINT;
        let next = tip + iron.velocity * dt;
        let step = next - tip;
        let hit = Dir3::new(step).ok().and_then(|way| {
            let hit = spatial.cast_ray(tip, way, step.length(), true, &filter)?;
            Some((hit.entity, tip + way * hit.distance, hit.normal))
        });
        place.rotation = Quat::from_rotation_arc(Vec3::Z, ahead);
        // The sea is no collider; what floats on it comes first.
        let under = next.y < WATER_LEVEL && hit.is_none_or(|(_, at, _)| at.y < WATER_LEVEL);
        if under {
            let share = ((tip.y - WATER_LEVEL) / (tip.y - next.y).max(1e-4)).clamp(0.0, 1.0);
            let at = tip.lerp(next, share);
            commands.burst(move |p| particles::impact(p, at, Vec3::Y, Surface::Water, 4.0));
            cues.write(SoundCue::at(Sfx::Splash, at).gain(0.8));
            place.translation = at - ahead * POINT;
            iron.velocity *= 0.3;
            iron.state = State::Sinking;
        } else if let Some((struck, at, normal)) = hit {
            place.translation = at - ahead * (POINT - BITE);
            iron.state = State::Stuck;
            let body = bodies.get(struck).map_or(struck, |of| of.body);
            if hauls.contains(body) {
                iron.caught = Some(body);
            }
            if plated.contains(body) {
                damage.write(PlatedDamage {
                    body,
                    part: struck,
                    amount: DAMAGE,
                });
            }
            commands.burst(move |p| particles::impact(p, at, normal, Surface::Stone, 3.5));
            if ships.contains(struck) {
                cues.write(SoundCue::at(Sfx::HitMetal, at));
                // Heard at the gun, however far the ship.
                cues.write(SoundCue::flat(Sfx::HitMarker));
            } else {
                cues.write(SoundCue::at(Sfx::HitRock, at));
            }
        } else if iron.age > FLIGHT {
            commands.entity(entity).try_despawn();
        } else {
            place.translation = next - ahead * POINT;
        }
    }
}

/// Reels in what the last iron of a gun holds.
pub(super) fn haul(
    time: Res<Time>,
    mut commands: Commands,
    mut guns: Query<(&mut HarpoonGun, &Transform), Without<Iron>>,
    mut irons: Query<(&Iron, &mut Transform)>,
    mut hauls: Query<(&mut Haul, &mut Transform), (Without<Iron>, Without<HarpoonGun>)>,
) {
    for (mut gun, place) in &mut guns {
        let Some((iron, _)) = gun.line else {
            continue;
        };
        let Ok((held, mut at)) = irons.get_mut(iron) else {
            continue;
        };
        let Some((body, (mut haul, mut load))) =
            (held.caught).and_then(|body| Some((body, hauls.get_mut(body).ok()?)))
        else {
            continue;
        };
        let to = (place.translation - load.translation).with_y(0.0);
        if to.length() < LANDS {
            haul.landed = true;
            commands.entity(iron).try_despawn();
            commands.entity(body).try_remove::<Drone>();
            continue;
        }
        // The line holds, and no other iron is loaded, until it is in.
        gun.loading = gun.loading.max(0.3);
        let step = to.normalize_or_zero() * REEL * time.delta_secs();
        load.translation += step;
        at.translation += step;
        commands.entity(body).try_insert(Drone {
            sfx: Sfx::Winch,
            reach: 60.0,
            speed: 1.0,
            level: 0.9,
        });
    }
}

/// Runs each line from its gun to its iron, until the next one is loaded.
pub(super) fn pay_out(
    mut guns: Query<(&mut HarpoonGun, &Transform)>,
    irons: Query<(&Iron, &Transform)>,
    lines: Query<&Mesh3d>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (mut gun, place) in &mut guns {
        let Some((iron, line)) = gun.line else {
            continue;
        };
        let end = irons.get(iron).ok().filter(|_| gun.loading > 0.0);
        let Some((iron, at)) = end else {
            commands.entity(line).try_despawn();
            gun.line = None;
            continue;
        };
        let from = gun.barrel(place).transform_point(PAN);
        // It hangs more as it slows.
        let sag = 0.002 + 0.002 * (iron.age - 1.0).clamp(0.0, 3.0);
        if let Ok(mesh) = lines.get(line)
            && let Some(mut mesh) = meshes.get_mut(&mesh.0)
        {
            *mesh = hanging_line(from, at.transform_point(SHACKLE), sag);
        }
    }
}

/// The view over the barrel of the manned gun.
pub(super) fn look(
    settings: Res<PlayerSettings>,
    manning: Res<Manning>,
    guns: Query<(&HarpoonGun, &Transform), Without<GameplayCamera>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<GameplayCamera>>,
) {
    let Some((gun, place)) = manning.0.and_then(|gun| guns.get(gun).ok()) else {
        return;
    };
    let Ok((mut camera, mut projection)) = cameras.single_mut() else {
        return;
    };
    let barrel = gun.barrel(place);
    camera.translation = barrel.transform_point(EYE);
    // The barrel fires along +Z, cameras look along -Z.
    camera.rotation = barrel.rotation * Quat::from_rotation_y(std::f32::consts::PI);
    if let Projection::Perspective(perspective) = projection.as_mut() {
        let wide = settings.graphics.field_of_view.to_radians();
        let zoom = 1.0_f32.lerp(ZOOM, gun.zoom);
        perspective.fov = 2.0 * ((wide / 2.0).tan() / zoom).atan();
    }
}
