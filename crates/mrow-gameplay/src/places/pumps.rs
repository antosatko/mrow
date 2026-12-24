//! The fuel pumps of gas stations: cut out of the station's model to stand by
//! themselves, so they can be broken. One that breaks blows up
//! (`weapons/fuel.rs`) and leaves the station dry for the day.

use avian3d::prelude::*;
use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*};

use super::PlaceAssets;
use crate::{
    lamps::LampGlass,
    terrain::{
        Collapsed, DistanceFade, PropModels, Site, SiteMap, Structure, Terrain, mesh_of, triangles,
    },
    visits::Visits,
    weather::Weather,
};

/// Where the pumps stand in the station's frame, on their island, and the
/// space one takes with its hoses.
const PUMPS: [Vec3; 2] = [Vec3::new(-2.0, 0.2, -11.0), Vec3::new(2.0, 0.2, -11.0)];
const SPACE: Vec3 = Vec3::new(1.3, 1.8, 0.9);
/// What of it is solid.
const SOLID: Vec3 = Vec3::new(0.72, 1.7, 0.5);

/// What one pump is drawn with: meshes about its foot, and which are lit.
#[derive(Default)]
pub(super) struct PumpModel(Vec<(Handle<Mesh>, Handle<StandardMaterial>, bool)>);

/// A pump whose model is yet to be drawn.
#[derive(Component)]
pub(super) struct Undrawn;

/// Takes the pumps out of the gas station's `models`. `glass` is the part
/// that is lit at night.
pub(super) fn cut_out(
    models: &mut PropModels,
    glass: Option<usize>,
    meshes: &mut Assets<Mesh>,
) -> PumpModel {
    let mut pump = PumpModel::default();
    let within = |at: Vec3, foot: Vec3| {
        let off = at - foot;
        off.x.abs() < SPACE.x / 2.0
            && off.z.abs() < SPACE.z / 2.0
            && (0.0..SPACE.y).contains(&off.y)
    };
    for (index, (handle, material, place)) in models.variants.iter_mut().flatten().enumerate() {
        let Some(mesh) = meshes.get(&*handle) else {
            continue;
        };
        let all = triangles(mesh, place);
        let middle = |i: usize| (all[i][0].at + all[i][1].at + all[i][2].at) / 3.0;
        let inside: Vec<Option<usize>> = (0..all.len())
            .map(|i| PUMPS.iter().position(|foot| within(middle(i), *foot)))
            .collect();
        if inside.iter().all(Option::is_none) {
            continue;
        }
        let one: Vec<_> = (all.iter().zip(&inside))
            .filter(|(_, pump)| **pump == Some(1))
            .map(|(triangle, _)| *triangle)
            .collect();
        let mut rest = mesh.clone();
        let kept = rest.indices().map(|indices| {
            let corners: Vec<u32> = indices.iter().map(|index| index as u32).collect();
            (corners.chunks_exact(3).zip(&inside))
                .filter(|(_, pump)| pump.is_none())
                .flat_map(|(corners, _)| corners.iter().copied())
                .collect()
        });
        if let Some(kept) = kept {
            rest.insert_indices(Indices::U32(kept));
        }
        *handle = meshes.add(rest);
        if !one.is_empty() {
            let mut mesh = mesh_of(&one, PUMPS[1]);
            // Kept here too, to be broken up (`terrain/shatter.rs`).
            mesh.asset_usage = RenderAssetUsages::all();
            pump.0
                .push((meshes.add(mesh), material.clone(), glass == Some(index)));
        }
    }
    pump
}

/// Stands the pumps of the gas station `site`, placed at `place` in `chunk`.
pub(super) fn stand(commands: &mut Commands, chunk: Entity, place: Transform) {
    for foot in PUMPS {
        commands.spawn((
            Name::new("Fuel pump"),
            Undrawn,
            place.mul_transform(Transform::from_translation(foot)),
            Visibility::default(),
            RigidBody::Static,
            Structure::FuelPump.standing(),
            Structure::FuelPump.sturdy(),
            Structure::layers(),
            Collider::compound(vec![(
                Vec3::Y * SOLID.y / 2.0,
                Quat::IDENTITY,
                Collider::cuboid(SOLID.x, SOLID.y, SOLID.z),
            )]),
            ChildOf(chunk),
        ));
    }
}

pub(super) fn draw(
    undrawn: Query<Entity, With<Undrawn>>,
    assets: Res<PlaceAssets>,
    mut commands: Commands,
) {
    let Some(pump) = &assets.pump else {
        return;
    };
    for entity in &undrawn {
        for (mesh, material, lit) in &pump.0 {
            let mut part = commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                DistanceFade,
                ChildOf(entity),
            ));
            if *lit {
                part.insert(LampGlass::WARM);
            }
        }
        commands.entity(entity).remove::<Undrawn>();
    }
}

/// Whether the pumps of `site` still lie in pieces.
pub(super) fn blown(site: &Site, visits: &Visits, weather: &Weather) -> bool {
    visits.blown(SiteMap::region_of(site.center), weather.today())
}

/// Remembers which stations have lost a pump.
pub(super) fn note_blown(
    mut collapsed: MessageReader<Collapsed>,
    terrain: Res<Terrain>,
    weather: Res<Weather>,
    mut visits: ResMut<Visits>,
) {
    for fallen in collapsed.read() {
        if fallen.structure == Structure::FuelPump
            && let Some(site) = terrain.height.site_near(fallen.at.xz())
        {
            visits.blow_up(SiteMap::region_of(site.center), weather.today());
        }
    }
}
