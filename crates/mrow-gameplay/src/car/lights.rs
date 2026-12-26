//! Head and tail lights of every car, on with the other lamps (`lamps.rs`):
//! glowing glass over the model's own lenses, and one beam for both
//! headlamps. The player's beam casts shadows from High shadows up.

use bevy::prelude::*;

use super::{AiCar, Car, CarMake};
use crate::{
    graphics::Quality,
    lamps::{LampGlass, LampLevel},
    parts::{Lens, PartSlot, lens},
    settings::PlayerSettings,
    vehicle::{VehicleBuild, VehicleModel},
};

/// Lumens of the beam at its brightest, by the same measure as `LAMPLIGHT`,
/// and its reach in metres.
const BEAM: f32 = 1.4e8;
const BEAM_RANGE: f32 = 75.0;
/// Half angles of the beam's bright middle and of all of it, and how far it
/// points down, in radians.
const CONE: (f32, f32) = (0.18, 0.52);
const DIP: f32 = 0.06;
const WHITE: Color = Color::srgb(1.0, 0.95, 0.86);

#[derive(Component)]
pub(super) struct Headlights;

#[derive(Resource)]
pub(super) struct LightAssets {
    /// A square one metre wide, facing +Z.
    pane: Handle<Mesh>,
    /// The same for round lamps.
    disc: Handle<Mesh>,
    head: Handle<StandardMaterial>,
    tail: Handle<StandardMaterial>,
}

/// Head and tail lenses, as `tools/blender_vehicles.py` places them.
const fn lenses(model: VehicleModel) -> (&'static [Lens], &'static [Lens]) {
    match model {
        VehicleModel::Hatchback => (
            const { &[lens(0.565, -0.09, -1.85, 0.22, 0.11)] },
            const { &[lens(0.64, -0.01, 1.882, 0.22, 0.085)] },
        ),
        VehicleModel::Rally => (
            const {
                &[
                    lens(0.485, -0.12, -2.06, 0.12, 0.11),
                    lens(0.65, -0.12, -2.06, 0.12, 0.11),
                ]
            },
            const { &[lens(0.58, 0.02, 2.082, 0.2, 0.11)] },
        ),
        VehicleModel::Truck => (
            const {
                &[
                    lens(0.545, 0.08, -2.412, 0.1, 0.1),
                    lens(0.715, 0.08, -2.412, 0.1, 0.1),
                ]
            },
            const { &[lens(0.835, 0.23, 2.49, 0.075, 0.11)] },
        ),
        VehicleModel::Buggy => (
            const { &[lens(0.2, 0.1, -1.575, 0.115, 0.115)] },
            const { &[lens(0.41, 0.08, 1.497, 0.085, 0.075)] },
        ),
    }
}

pub(super) fn setup_lights(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glass = || {
        materials.add(StandardMaterial {
            base_color: Color::BLACK,
            ..default()
        })
    };
    let (head, tail) = (glass(), glass());
    commands.insert_resource(LightAssets {
        pane: meshes.add(Rectangle::new(1.0, 1.0)),
        disc: meshes.add(Circle::new(0.5)),
        head,
        tail,
    });
}

/// A car with its lights on, and the nose and tail they are in, if it is put
/// together from parts.
#[derive(Component, PartialEq, Eq)]
pub(super) struct Lit(Option<(usize, usize)>);

/// Fits lights to new cars, and again when the player's gets another nose or
/// tail.
pub(super) fn fit_lights(
    cars: Query<(Entity, Option<&CarMake>, Option<&Lit>), Or<(With<Car>, Added<AiCar>)>>,
    fitted: Query<(Entity, &ChildOf), Or<(With<LampGlass>, With<Headlights>)>>,
    build: Res<VehicleBuild>,
    assets: Res<LightAssets>,
    mut commands: Commands,
) {
    for (car, make, lit) in &cars {
        let parts = (build.custom)
            .filter(|_| make.is_none())
            .map(|custom| (custom.index(PartSlot::Nose), custom.index(PartSlot::Tail)));
        if lit == Some(&Lit(parts)) {
            continue;
        }
        for (lamp, of) in &fitted {
            if of.parent() == car {
                commands.entity(lamp).despawn();
            }
        }
        commands.entity(car).insert(Lit(parts));
        let (heads, tails) = match (make, &build.custom) {
            (Some(make), _) => lenses(make.model),
            (None, Some(custom)) => custom.lenses(),
            (None, None) => lenses(build.model),
        };
        let front = heads.first().map_or(Vec3::NEG_Z * 1.9, |lens| lens.at);
        let ahead = Quat::from_rotation_y(std::f32::consts::PI);
        for (lenses, material, turn, glow) in [
            (heads, &assets.head, ahead, LinearRgba::rgb(9.0, 8.4, 7.0)),
            (
                tails,
                &assets.tail,
                Quat::IDENTITY,
                LinearRgba::rgb(3.0, 0.06, 0.04),
            ),
        ] {
            for lens in lenses {
                let glass = if lens.round() {
                    &assets.disc
                } else {
                    &assets.pane
                };
                for side in [-1.0, 1.0] {
                    commands.spawn((
                        Mesh3d(glass.clone()),
                        MeshMaterial3d(material.clone()),
                        LampGlass {
                            glow,
                            overlay: true,
                            always: false,
                        },
                        Transform::from_translation(lens.at * Vec3::new(side, 1.0, 1.0))
                            .with_rotation(turn)
                            .with_scale(lens.size.extend(1.0)),
                        Visibility::Hidden,
                        ChildOf(car),
                    ));
                }
            }
        }
        commands.spawn((
            Headlights,
            SpotLight {
                color: WHITE,
                intensity: 0.0,
                range: BEAM_RANGE,
                inner_angle: CONE.0,
                outer_angle: CONE.1,
                ..default()
            },
            // Ahead of the bumper, so the car does not shade its own beam.
            Transform::from_xyz(0.0, front.y + 0.25, front.z - 0.35)
                .with_rotation(Quat::from_rotation_x(-DIP)),
            Visibility::Hidden,
            ChildOf(car),
        ));
    }
}

/// Turns the beams on and off with the other lamps.
pub(super) fn shine(
    level: Res<LampLevel>,
    settings: Res<PlayerSettings>,
    players: Query<(), With<Car>>,
    mut beams: Query<(Ref<Headlights>, &ChildOf, &mut SpotLight, &mut Visibility)>,
) {
    for (beam, car, mut light, mut visibility) in &mut beams {
        if !(level.is_changed() || settings.is_changed() || beam.is_added()) {
            continue;
        }
        light.intensity = BEAM * level.0;
        light.shadow_maps_enabled = players.contains(car.parent())
            && matches!(settings.graphics.shadows, Quality::High | Quality::Ultra);
        visibility.set_if_neq(if level.0 > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
