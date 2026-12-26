//! What the rock of the Reefs is made of on screen (`rock.wesl`).

use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

use crate::weather::Weather;

const ROCK: &str = "embedded://mrow_gameplay/reefs/rock.wesl";

pub(super) type RockMaterial = ExtendedMaterial<StandardMaterial, RockExtension>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub(super) struct RockExtension {
    /// How wet the weather made it, 0 to 1, in `x`; 1 in `y` for basalt.
    #[uniform(100)]
    state: Vec4,
    /// Upright to its beds, in the world.
    #[uniform(100)]
    dip: Vec4,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    albedo: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    normal: Handle<Image>,
}

impl MaterialExtension for RockExtension {
    fn fragment_shader() -> ShaderRef {
        ROCK.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        ROCK.into()
    }
}

pub(super) fn plugin(app: &mut App) {
    embedded_asset!(app, "rock.wesl");
    #[cfg(feature = "raytracing")]
    crate::graphics::rays_see(app, |rock: &RockExtension| {
        if rock.state.y > 0.5 {
            LinearRgba::rgb(0.06, 0.06, 0.06)
        } else {
            LinearRgba::rgb(0.24, 0.21, 0.16)
        }
    });
    app.add_plugins(MaterialPlugin::<RockMaterial>::default());
}

/// Rock in the ground's textures, with its beds upright to `dip`.
pub(super) fn rock(textures: &[Handle<Image>; 2], dip: Vec3, basalt: bool) -> RockMaterial {
    let [albedo, normal] = textures.clone();
    RockMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.9,
            reflectance: 0.3,
            ..default()
        },
        extension: RockExtension {
            state: Vec4::new(0.0, f32::from(basalt), 0.0, 0.0),
            dip: dip.extend(0.0),
            albedo,
            normal,
        },
    }
}

/// Keeps the rock as wet as the weather made it, in steps too small to see,
/// since every change uploads the material again.
pub(super) fn wet(weather: Res<Weather>, mut rocks: ResMut<Assets<RockMaterial>>) {
    let wet = (weather.wet() * 32.0).round() / 32.0;
    let stale: Vec<_> = (rocks.iter())
        .filter(|(_, rock)| rock.extension.state.x != wet)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut rock) = rocks.get_mut(id) {
            rock.extension.state.x = wet;
        }
    }
}
