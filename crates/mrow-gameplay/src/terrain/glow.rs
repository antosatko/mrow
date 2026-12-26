//! The light of what glows by night in the swamps (`marsh_cover.rs`): a few
//! real lights without shadows, which pass between the plants nearest the
//! eye and shine in the ground fog too, and by day the plants glow faintly.

use bevy::{platform::collections::HashMap, prelude::*};
use mrow_core::state::AppState;

use crate::{camera::GameplayCamera, environment::MistLamp, tuning::tune, weather::Weather};

const LAMPS: usize = 5;
/// How far ahead of the eye they are looked for, how far from there they
/// still shine, and over how many metres one fades as it passes on.
const AHEAD: f32 = 8.0;
const NEAR: f32 = 38.0;
const HANDOVER: f32 = 5.0;
const LUMENS: f32 = 3.2e5;
const REACH: f32 = 7.0;
/// The share of their glow that plants keep by day.
const BY_DAY: f32 = 0.08;
/// How strongly the fog about one glows, in fireflies.
const MIST: f32 = 5.6;

/// Glows by night in this colour, as strongly as this many of the
/// brightest mushrooms.
#[derive(Component, Clone, Copy)]
pub(super) struct Glows {
    pub tint: Vec3,
    pub strength: f32,
}

/// The part of a model that glows, whose material fades by day.
#[derive(Component)]
pub(super) struct GlowPart;

#[derive(Component)]
pub(super) struct GlowLamp;

pub(super) fn spawn_lamps(mut commands: Commands) {
    for _ in 0..LAMPS {
        commands.spawn((
            Name::new("Plant light"),
            GlowLamp,
            PointLight {
                intensity: 0.0,
                range: REACH,
                ..default()
            },
            MistLamp {
                tint: LinearRgba::BLACK,
                strength: 0.0,
            },
            Visibility::Hidden,
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn shine(
    weather: Res<Weather>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    plants: Query<(&Glows, &GlobalTransform)>,
    mut lamps: Query<
        (
            &mut PointLight,
            &mut MistLamp,
            &mut Transform,
            &mut Visibility,
        ),
        With<GlowLamp>,
    >,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    let gain = weather.day().night * tune("plant-light", 1.0);
    let from = camera.translation() + camera.forward().with_y(0.0).normalize_or_zero() * AHEAD;
    let mut near: Vec<(f32, Vec3, Glows)> = Vec::new();
    if gain > 0.0 {
        near.extend(plants.iter().filter_map(|(glows, place)| {
            let away = place.translation().distance(from);
            (away < NEAR).then_some((away, place.translation(), *glows))
        }));
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    }
    let edge = near.get(LAMPS).map_or(NEAR, |next| next.0);
    let mut near = near.into_iter();
    for (mut light, mut mist, mut place, mut visibility) in &mut lamps {
        let Some((away, at, Glows { tint, strength })) = near.next() else {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
                mist.strength = 0.0;
            }
            continue;
        };
        let strong = ((edge - away) / HANDOVER).clamp(0.0, 1.0) * gain * strength;
        visibility.set_if_neq(Visibility::Visible);
        light.intensity = LUMENS * strong;
        light.color = Color::linear_rgb(tint.x, tint.y, tint.z);
        mist.strength = MIST * strong;
        mist.tint = LinearRgba::rgb(tint.x, tint.y, tint.z);
        place.translation = at + Vec3::Y * 0.7;
    }
}

/// Fades what glows by day. Every plant of a look shares its material, so
/// there are only a few to change.
pub(super) fn fade_by_day(
    weather: Res<Weather>,
    fresh: Query<&MeshMaterial3d<StandardMaterial>, Added<GlowPart>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut full: Local<HashMap<AssetId<StandardMaterial>, LinearRgba>>,
    mut shown: Local<f32>,
) {
    let mut found = false;
    for material in &fresh {
        if !full.contains_key(&material.id())
            && let Some(look) = materials.get(material.id())
        {
            full.insert(material.id(), look.emissive);
            found = true;
        }
    }
    // In steps, so that the materials rarely change.
    let level = BY_DAY + (1.0 - BY_DAY) * (weather.day().night * 32.0).round() / 32.0;
    if !found && level == *shown {
        return;
    }
    *shown = level;
    for (&id, &emissive) in full.iter() {
        if let Some(mut material) = materials.get_mut(id) {
            material.emissive = emissive * level;
        }
    }
}
