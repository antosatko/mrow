//! Render scale (`GraphicsSettings::render_scale`): below 100 % the gameplay
//! camera draws into an image at that share of the window's resolution, and
//! a sprite stretches it over the window under the interface, which the
//! interface camera still draws at full resolution.

use bevy::{
    camera::RenderTarget,
    image::ImageSampler,
    prelude::*,
    render::render_resource::TextureFormat,
    window::{PrimaryWindow, WindowRef},
};
use mrow_core::state::AppState;

use crate::{camera::GameplayCamera, settings::PlayerSettings};

/// The image the gameplay camera draws into while scaled.
#[derive(Resource)]
struct Scaled {
    image: Handle<Image>,
    size: UVec2,
}

/// The sprite that shows the scaled image. The interface's `Camera2d`
/// draws it before the interface, over the cleared window.
#[derive(Component)]
struct SceneDisplay;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, apply.run_if(in_state(AppState::InGame)))
        .add_systems(OnExit(AppState::InGame), forget);
}

fn apply(
    settings: Res<PlayerSettings>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<Entity, With<GameplayCamera>>,
    mut displays: Query<&mut Sprite, With<SceneDisplay>>,
    scaled: Option<Res<Scaled>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let scale = settings.graphics.render_scale / 100.0;
    let physical = window.physical_size();
    if scale >= 0.999 || physical.min_element() == 0 {
        if let Some(scaled) = scaled {
            commands
                .entity(*camera)
                .insert(RenderTarget::Window(WindowRef::Primary));
            images.remove(&scaled.image);
            commands.remove_resource::<Scaled>();
        }
        for mut sprite in &mut displays {
            sprite.custom_size = Some(Vec2::ZERO);
        }
        return;
    }
    let size = (physical.as_vec2() * scale)
        .round()
        .as_uvec2()
        .max(UVec2::ONE);
    let image = match scaled {
        Some(scaled) if scaled.size == size => scaled.image.clone(),
        old => {
            let mut target =
                Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
            // Smooths the stretch; sharpening (`graphics`) runs before it.
            target.sampler = ImageSampler::linear();
            let image = images.add(target);
            if let Some(old) = old {
                images.remove(&old.image);
            }
            commands
                .entity(*camera)
                .insert(RenderTarget::Image(image.clone().into()));
            commands.insert_resource(Scaled {
                image: image.clone(),
                size,
            });
            image
        }
    };
    let cover = Some(window.size());
    if displays.is_empty() {
        commands.spawn((
            Name::new("Scaled 3D view"),
            SceneDisplay,
            Sprite {
                image,
                custom_size: cover,
                ..default()
            },
            Transform::default(),
            DespawnOnExit::<AppState>(AppState::InGame),
        ));
        return;
    }
    for mut sprite in &mut displays {
        if sprite.image != image {
            sprite.image = image.clone();
        }
        if sprite.custom_size != cover {
            sprite.custom_size = cover;
        }
    }
}

/// Drops the image when the game ends; the camera and sprite go with it.
fn forget(scaled: Option<Res<Scaled>>, mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    if let Some(scaled) = scaled {
        images.remove(&scaled.image);
        commands.remove_resource::<Scaled>();
    }
}
