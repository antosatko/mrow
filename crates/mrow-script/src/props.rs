//! Things in the world as scripts see them: what is near, what a ray hits,
//! and simple bodies or models a script puts there to try something out.

use avian3d::prelude::*;
use bevy::{ecs::system::SystemState, prelude::*, world_serialization::WorldAssetRoot};
use mrow_gameplay::car::Car;
use serde_json::{Value, json};

use crate::api::{Answer, in_game, list, need, number, numbers, short, vector};

/// Entities `mrow.near` lists unless told otherwise.
const LISTED: usize = 20;

/// Put there by a script; `Some` names the WebAssembly script, whose things
/// go when it stops.
#[derive(Component)]
pub struct Scripted(pub Option<String>);

/// The WebAssembly script running now, which owns what is spawned.
#[derive(Resource, Default)]
pub struct Running(pub Option<String>);

pub fn near(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let radius = number(params, "radius").unwrap_or(30.0);
    let limit = number(params, "limit").map_or(LISTED, |limit| limit as usize);
    let wanted = (params.get("name").and_then(Value::as_str)).map(str::to_lowercase);
    let detailed = params.get("components").and_then(Value::as_bool) == Some(true);
    let mut cars = world.query_filtered::<&GlobalTransform, With<Car>>();
    let car = cars.iter(world).next().map(GlobalTransform::translation);
    let center = vector(params, "at")?.or(car).ok_or("there is no car")?;

    let mut found: Vec<(f32, Entity, Vec3, String)> = world
        .query::<(Entity, &GlobalTransform, Option<&Name>)>()
        .iter(world)
        .filter_map(|(entity, place, name)| {
            let at = place.translation();
            let distance = at.distance(center);
            let name = name.map_or("", Name::as_str);
            let fits = wanted
                .as_ref()
                .is_none_or(|wanted| name.to_lowercase().contains(wanted));
            (distance <= radius && fits).then(|| (distance, entity, at, name.to_owned()))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total = found.len();
    let entities: Vec<_> = (found.into_iter().take(limit))
        .map(|(distance, entity, at, name)| {
            let mut answer = json!({
                "id": entity.to_bits(), "name": name, "pos": list(at), "distance": short(distance),
            });
            if detailed && let Ok(components) = world.inspect_entity(entity) {
                let names =
                    components.map(|(_, component)| component.name().shortname().to_string());
                answer["components"] = names.collect();
            }
            answer
        })
        .collect();
    Ok(json!({ "total": total, "entities": entities }))
}

pub fn ray(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let (from, to) = (need(params, "from")?, need(params, "to")?);
    let Ok((direction, length)) = Dir3::new_and_length(to - from) else {
        return Err("from and to are the same point".into());
    };
    let mut filter = SpatialQueryFilter::default();
    if params.get("car").and_then(Value::as_bool) == Some(false) {
        let mut cars = world.query_filtered::<Entity, With<Car>>();
        filter = filter.with_excluded_entities(cars.iter(world));
    }
    let mut state = SystemState::<SpatialQuery>::new(world);
    let query = state.get(world).map_err(|error| error.to_string())?;
    let Some(hit) = query.cast_ray(from, direction, length, true, &filter) else {
        return Ok(Value::Null);
    };
    Ok(json!({
        "id": hit.entity.to_bits(),
        "name": world.get::<Name>(hit.entity).map_or("", Name::as_str),
        "distance": short(hit.distance),
        "pos": list(from + *direction * hit.distance),
        "normal": list(hit.normal),
    }))
}

/// Degrees about x, y and z.
fn turned(params: &Value) -> Result<Option<Quat>, String> {
    Ok(vector(params, "turn")?.map(|turn| {
        let turn = turn * std::f32::consts::PI / 180.0;
        Quat::from_euler(EulerRot::YXZ, turn.y, turn.x, turn.z)
    }))
}

pub fn spawn(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let place = Transform::from_translation(need(params, "at")?)
        .with_rotation(turned(params)?.unwrap_or_default());
    let owner = Scripted(world.resource::<Running>().0.clone());
    if let Some(model) = params.get("model").and_then(Value::as_str) {
        let scale = number(params, "scale").unwrap_or(1.0);
        let scene = GltfAssetLabel::Scene(0).from_asset(model.to_owned());
        let scene = world.resource::<AssetServer>().load(scene);
        let entity = world.spawn((
            Name::new(format!("Script model {model}")),
            WorldAssetRoot(scene),
            place.with_scale(Vec3::splat(scale)),
            owner,
        ));
        return Ok(json!({ "id": entity.id().to_bits() }));
    }

    let size = vector(params, "size")?.unwrap_or(Vec3::ONE);
    if size.min_element() <= 0.0 {
        return Err("size must be positive".into());
    }
    let (mesh, collider) = match params.get("shape").and_then(Value::as_str) {
        Some("box") => (
            Cuboid::from_size(size).mesh().build(),
            Collider::cuboid(size.x, size.y, size.z),
        ),
        Some("ball") => (
            Sphere::new(size.x / 2.0).mesh().build(),
            Collider::sphere(size.x / 2.0),
        ),
        Some("cylinder") => (
            Cylinder::new(size.x / 2.0, size.y).mesh().build(),
            Collider::cylinder(size.x / 2.0, size.y),
        ),
        _ => return Err("shape must be box, ball or cylinder, or give a model".into()),
    };
    let body = match params.get("body").and_then(Value::as_str) {
        None | Some("static") => Some(RigidBody::Static),
        Some("dynamic") => Some(RigidBody::Dynamic),
        Some("none") => None,
        Some(other) => return Err(format!("body cannot be {other}")),
    };
    let color = match params.get("color") {
        Some(color) => numbers::<3>(color).ok_or("color must be [r, g, b] from 0 to 1")?,
        None => [1.0, 0.45, 0.1],
    };
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(Color::srgb_from_array(color));
    let mut entity = world.spawn((
        Name::new("Script body"),
        Mesh3d(mesh),
        MeshMaterial3d(material),
        place,
        owner,
    ));
    if let Some(body) = body {
        entity.insert((body, collider));
        if let Some(mass) = number(params, "mass").filter(|mass| *mass > 0.0) {
            entity.insert(Mass(mass));
        }
    }
    Ok(json!({ "id": entity.id().to_bits() }))
}

fn scripted(world: &World, params: &Value) -> Result<Entity, String> {
    let entity = (params.get("id").and_then(Value::as_u64))
        .and_then(Entity::try_from_bits)
        .ok_or("id is missing or no entity's")?;
    // The game's own things have owners that expect to find them.
    match world.get::<Scripted>(entity) {
        Some(_) => Ok(entity),
        None => Err("that was not spawned by mrow.spawn, or is gone".into()),
    }
}

pub fn shift(world: &mut World, params: &Value) -> Answer {
    let entity = scripted(world, params)?;
    let (at, turn) = (vector(params, "at")?, turned(params)?);
    let velocity = vector(params, "velocity")?;
    let mut entity = world.entity_mut(entity);
    if let Some(mut place) = entity.get_mut::<Transform>() {
        place.translation = at.unwrap_or(place.translation);
        place.rotation = turn.unwrap_or(place.rotation);
    }
    if let (Some(velocity), Some(mut speed)) = (velocity, entity.get_mut::<LinearVelocity>()) {
        speed.0 = velocity;
    }
    Ok(Value::Null)
}

pub fn despawn(world: &mut World, params: &Value) -> Answer {
    if params.get("id").is_some() {
        let entity = scripted(world, params)?;
        world.despawn(entity);
        return Ok(json!(1));
    }
    Ok(json!(clear(world, |_| true)))
}

/// Removes what the scripts `which` picks have spawned.
pub fn clear(world: &mut World, which: impl Fn(Option<&str>) -> bool) -> usize {
    let mut things = world.query::<(Entity, &Scripted)>();
    let gone: Vec<_> = (things.iter(world))
        .filter(|(_, thing)| which(thing.0.as_deref()))
        .map(|(entity, _)| entity)
        .collect();
    for entity in &gone {
        world.despawn(*entity);
    }
    gone.len()
}
