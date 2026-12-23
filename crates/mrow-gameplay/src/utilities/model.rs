//! What the fitted utilities look like on the car, rebuilt when another is
//! fitted, and their moving parts: flames, the shield's bubble, wings, the
//! propeller, and a waving paw.

mod files;
mod shapes;

use avian3d::prelude::LinearVelocity;
use bevy::{light::NotShadowCaster, prelude::*};

use super::{Utilities, Utility, UtilitySlot, UtilitySlots};
use crate::{
    car::{Car, CarControls},
    particles::{self, Particles},
    vehicle::{VehicleBuild, VehicleModel},
};

/// The root of one slot's model, a child of the car.
#[derive(Component, Debug)]
pub(super) struct UtilityModel {
    slot: UtilitySlot,
    utility: Utility,
}

/// How a part moves.
#[derive(Component, Clone, Copy, Debug)]
pub(super) enum Motion {
    /// Burns backward while the utility works, out of a bell this wide.
    Exhaust { radius: f32 },
    /// Shown only while the utility works.
    WhileOn,
    /// Turns about its Z axis, faster with the throttle.
    Propeller,
    /// Turns about its Y axis.
    Spin,
    /// Beckons.
    Wave,
}

/// The utility a moving part belongs to.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct PartOf(Utility);

/// The body a utility is fitted to.
#[derive(Clone, Copy, Debug)]
struct Fit {
    half: Vec3,
    roof: Vec3,
    hood: Vec3,
    tail: Vec3,
}

/// Spawns parts of one utility.
struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    root: Entity,
    utility: Utility,
}

impl Builder<'_, '_, '_> {
    fn part(&mut self, mesh: impl Into<Mesh>, paint: StandardMaterial, at: Transform) -> Entity {
        let root = self.root;
        self.part_on(root, mesh, paint, at)
    }

    fn part_on(
        &mut self,
        parent: Entity,
        mesh: impl Into<Mesh>,
        paint: StandardMaterial,
        at: Transform,
    ) -> Entity {
        self.commands
            .spawn((
                Mesh3d(self.meshes.add(mesh)),
                MeshMaterial3d(self.materials.add(paint)),
                at,
                ChildOf(parent),
            ))
            .id()
    }

    fn moving(&mut self, part: Entity, motion: Motion) {
        self.commands
            .entity(part)
            .insert((motion, PartOf(self.utility)));
        if matches!(motion, Motion::WhileOn) {
            self.commands.entity(part).insert(Visibility::Hidden);
        }
    }

    /// An empty part others hang on, to move together.
    fn pivot(&mut self, at: Transform, motion: Motion) -> Entity {
        let pivot = self
            .commands
            .spawn((at, Visibility::default(), ChildOf(self.root)))
            .id();
        self.moving(pivot, motion);
        pivot
    }

    /// The shield's bubble round a body of half size `half`.
    fn bubble(&mut self, half: Vec3) {
        let bubble = self.part(
            Sphere::new(1.0),
            StandardMaterial {
                base_color: Color::srgba(0.3, 0.7, 1.0, 0.12),
                emissive: LinearRgba::rgb(0.03, 0.12, 0.25),
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                perceptual_roughness: 0.1,
                ..default()
            },
            Transform::from_xyz(0.0, 0.3, 0.0).with_scale(Vec3::new(
                half.x + 1.2,
                half.y + 1.6,
                half.z + 1.0,
            )),
        );
        self.commands.entity(bubble).insert(NotShadowCaster);
        self.moving(bubble, Motion::WhileOn);
    }

    /// Where a rocket of radius `radius`, whose bell ends at `nozzle`, burns.
    fn flame(&mut self, nozzle: Vec3, radius: f32) {
        self.pivot(
            Transform::from_translation(nozzle),
            Motion::Exhaust { radius },
        );
    }
}

fn glow(r: f32, g: f32, b: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(r, g, b),
        emissive: LinearRgba::rgb(r, g, b) * 10.0,
        ..default()
    }
}

/// Builds each slot's model when what is fitted there has none yet.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_models(
    mut commands: Commands,
    utilities: Res<Utilities>,
    build: Res<VehicleBuild>,
    asset_server: Res<AssetServer>,
    cars: Query<Entity, With<Car>>,
    models: Query<(Entity, &UtilityModel)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    for slot in UtilitySlot::ALL {
        let fitted = utilities.fitted(slot);
        let current = models.iter().find(|(_, model)| model.slot == slot);
        if current.map(|(_, model)| model.utility) == fitted {
            continue;
        }
        if let Some((old, _)) = current {
            commands.entity(old).despawn();
        }
        let Some(utility) = fitted else {
            continue;
        };
        let root = spawn_look(
            &mut commands,
            &mut meshes,
            &mut materials,
            &asset_server,
            car,
            build.model,
            utility,
        );
        commands.entity(root).insert(UtilityModel { slot, utility });
    }
}

/// Hangs `utility`'s model on a `car` of this vehicle model, which may be
/// only for show. Returns the model's root.
pub(crate) fn spawn_look(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    car: Entity,
    model: VehicleModel,
    utility: Utility,
) -> Entity {
    let root = commands
        .spawn((
            Name::new(format!("{utility:?}")),
            Transform::default(),
            Visibility::default(),
            ChildOf(car),
        ))
        .id();
    let mut builder = Builder {
        commands,
        meshes,
        materials,
        root,
        utility,
    };
    let spec = model.spec();
    let fit = Fit {
        half: spec.body_half_size,
        roof: spec.gun_mount,
        hood: spec.hood_mount,
        tail: spec.back_mount,
    };
    if !files::spawn(&mut builder, asset_server, utility, fit) {
        shapes::spawn(&mut builder, utility, fit);
    }
    root
}

pub(super) fn animate_models(
    time: Res<Time>,
    slots: Res<UtilitySlots>,
    controls: Res<CarControls>,
    mut parts: Query<(&Motion, &PartOf, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs();
    for (motion, part, mut transform, mut visibility) in &mut parts {
        let on = slots.working(part.0);
        match motion {
            Motion::Exhaust { .. } => {}
            Motion::WhileOn => {
                visibility.set_if_neq(if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            Motion::Propeller => {
                transform.rotate_local_z((1.5 + controls.throttle * 22.0) * dt);
            }
            Motion::Spin => transform.rotate_local_y(if on { 9.0 } else { 1.0 } * dt),
            Motion::Wave => {
                transform.rotation = Quat::from_rotation_x(0.35 + 0.45 * (t * 4.0).sin());
            }
        }
    }
}

/// Fire and smoke behind the rockets that burn.
pub(super) fn burn_rockets(
    time: Res<Time>,
    slots: Res<UtilitySlots>,
    mut particles: ResMut<Particles>,
    cars: Query<&LinearVelocity, With<Car>>,
    parts: Query<(&Motion, &PartOf, &GlobalTransform)>,
) {
    let dt = time.delta_secs();
    let Ok(velocity) = cars.single() else {
        return;
    };
    for (motion, part, place) in &parts {
        let Motion::Exhaust { radius } = *motion else {
            continue;
        };
        if dt > 0.0 && slots.working(part.0) {
            // Where the bell is by now: its place is the last frame's.
            let at = place.translation() + velocity.0 * dt;
            particles::exhaust(
                &mut particles,
                at,
                place.back().into(),
                velocity.0,
                radius,
                dt,
            );
        }
    }
}
