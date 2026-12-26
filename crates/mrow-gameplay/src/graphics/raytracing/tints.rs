//! What rays see of materials of the game's own that extend
//! `StandardMaterial`: Solari knows only that, so each gets a plain one in
//! about its colour.

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
};

use super::{Raytracing, Tinting};

/// What rays see of the mesh it is on, instead of what is drawn.
#[derive(Component, PartialEq)]
pub(super) struct RayPaint(pub Handle<StandardMaterial>);

type Extended<E> = ExtendedMaterial<StandardMaterial, E>;

/// Lets rays hit meshes with this material, whose own colour `tint`
/// multiplies.
pub(crate) fn rays_see<E: MaterialExtension>(app: &mut App, tint: fn(&E) -> LinearRgba) {
    let paint = move |raytracing: Res<Raytracing>,
                      meshes: Query<(Entity, &MeshMaterial3d<Extended<E>>, Option<&RayPaint>)>,
                      mut sources: ResMut<Assets<Extended<E>>>,
                      mut materials: ResMut<Assets<StandardMaterial>>,
                      mut known: Local<
        HashMap<AssetId<Extended<E>>, (LinearRgba, Handle<StandardMaterial>)>,
    >,
                      mut commands: Commands| {
        if raytracing.is_changed() {
            // What is iterated so is prepared again, for the other way of
            // drawing.
            sources.iter_mut().for_each(drop);
        }
        if !raytracing.0 {
            known.clear();
            return;
        }
        known.retain(|id, _| sources.contains(*id));
        for (entity, material, painted) in &meshes {
            let Some(source) = sources.get(&material.0) else {
                continue;
            };
            let color = tint(&source.extension);
            let id = material.0.id();
            if known.get(&id).is_none_or(|(known, _)| *known != color) {
                let base = source.base.base_color.to_linear();
                let paint = materials.add(StandardMaterial {
                    base_color: Color::linear_rgb(
                        base.red * color.red,
                        base.green * color.green,
                        base.blue * color.blue,
                    ),
                    ..source.base.clone()
                });
                known.insert(id, (color, paint));
            }
            let paint = RayPaint(known[&id].1.clone());
            if painted != Some(&paint) {
                commands.entity(entity).try_insert(paint);
            }
        }
    };
    app.add_systems(Update, paint.in_set(Tinting));
}
