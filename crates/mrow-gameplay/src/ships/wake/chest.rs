//! What the wrecks leave: a chest that drifts in off the harpoon gun, to be
//! reeled in, with the cannon's coaxial gun in it or, once that is owned,
//! other upgrades.

use avian3d::prelude::*;
use bevy::{gltf::GltfAssetLabel, prelude::*, world_serialization::WorldAssetRoot};
use mrow_core::state::AppState;

use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    environment::MistLamp,
    layers::GameLayer,
    notifications::GameNotice,
    particles::{self, Burst as _},
    reefs::{Haul, ReefSurf},
    shops::Scrap,
    terrain::WATER_LEVEL,
    weapons::{Armory, Loadout, ShotRng, Upgrade},
};

/// Where off the gun the chest drifts to, clear of its barrel, and how fast.
pub(super) const OFFING: Vec3 = Vec3::new(15.0, 0.0, 48.0);
const DRIFT: f32 = 12.0;
/// How near the car opens it itself, and how far off it is lost.
const TOUCH: f32 = 7.0;
const LOST: f32 = 900.0;
/// Scrap in the chest.
const SCRAP: u32 = 150;

/// The loot, afloat.
#[derive(Component)]
pub(super) struct SeaChest {
    /// Where it drifts to.
    rest: Vec2,
}

/// Lets a chest go where a ship went down, to drift to `rest`.
pub(super) fn set_afloat(commands: &mut Commands, server: &AssetServer, from: Vec3, rest: Vec2) {
    let scene = GltfAssetLabel::Scene(0).from_asset("props/sea-chest.glb");
    commands.spawn((
        Name::new("Sea chest"),
        SeaChest { rest },
        Haul::default(),
        WorldAssetRoot(server.load(scene)),
        Transform::from_translation(from.with_y(WATER_LEVEL)),
        RigidBody::Kinematic,
        // Larger than it looks: an iron is hard to place at this distance.
        Collider::sphere(2.2),
        CollisionLayers::new([GameLayer::Prop], LayerMask::ALL),
        PointLight {
            color: Color::srgb(1.0, 0.75, 0.4),
            intensity: 2.0e7,
            range: 34.0,
            ..default()
        },
        MistLamp {
            tint: LinearRgba::rgb(1.0, 0.7, 0.35),
            strength: 4.0,
        },
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Lets the chest drift in and ride the waves.
pub(super) fn float(
    time: Res<Time>,
    surf: Res<ReefSurf>,
    mut chests: Query<(&mut SeaChest, &Haul, &mut Transform)>,
) {
    let now = time.elapsed_secs_wrapped();
    for (mut chest, haul, mut place) in &mut chests {
        let at = place.translation.xz();
        let to = chest.rest - at;
        // Once reeled in past it, it does not drift back out.
        if haul.landed || to.length() < 2.0 {
            chest.rest = at;
        } else if to.length() > 2.0 {
            let step = to.clamp_length_max(DRIFT * time.delta_secs());
            place.translation += Vec3::new(step.x, 0.0, step.y);
        }
        place.translation.y = WATER_LEVEL + surf.lift(place.translation.xz());
        place.rotation = Quat::from_euler(
            EulerRot::YXZ,
            now * 0.12,
            0.09 * (now * 1.3).sin(),
            0.12 * (now * 0.9).sin(),
        );
    }
}

/// Gives the player what is in a chest that has been brought in.
#[allow(clippy::too_many_arguments)]
pub(super) fn open(
    mut commands: Commands,
    cars: Query<&Transform, With<Car>>,
    chests: Query<(Entity, &Haul, &Transform), (With<SeaChest>, Without<Car>)>,
    mut armory: ResMut<Armory>,
    loadout: Res<Loadout>,
    mut scrap: ResMut<Scrap>,
    mut rng: ResMut<ShotRng>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    for (entity, haul, place) in &chests {
        let off = place.translation.distance(car.translation);
        if off > LOST {
            commands.entity(entity).despawn();
        }
        if !haul.landed && off > TOUCH {
            continue;
        }
        commands.entity(entity).despawn();
        cues.write(SoundCue::at(Sfx::ChestOpen, place.translation));
        let at = place.translation;
        commands.burst(move |p| particles::splash(p, at, 1.6));
        let owned = armory.count(Upgrade::Coax) > 0
            || (loadout.owned()).any(|gun| gun.build.has(Upgrade::Coax));
        let found = if owned {
            vec![
                Upgrade::drawn((rng.next() * 1.0e6) as u32),
                Upgrade::drawn((rng.next() * 1.0e6) as u32),
            ]
        } else {
            vec![Upgrade::Coax]
        };
        for upgrade in found {
            armory.stash.push(upgrade);
            notices.write(GameNotice::Found(upgrade));
        }
        scrap.0 += SCRAP;
        notices.write(GameNotice::Salvaged { scrap: SCRAP });
    }
}
