//! Lamps: the light of street and station lamps, yard lights, and cars'
//! head and tail lights, which come on as weather or night takes the daylight.
//! `Lamp` is a light, `LampGlass` a mesh that glows with it, and `LampPost`
//! what goes dark when the prop carrying it is knocked over. Lamps by the
//! camera cast light; farther ones only glow.

use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{GameplaySet, camera::GameplayCamera, terrain::StandingProp, weather::Weather};

/// Lumens of a lamp: enough to see by with eyes, and an exposure, set for
/// daylight.
pub(crate) const LAMPLIGHT: f32 = 4.5e6;
/// The colour of lamplight, and of the glass it comes from.
pub(crate) const LAMP_COLOR: Color = Color::srgb(1.0, 0.87, 0.68);
pub(crate) const LAMP_GLOW: LinearRgba = LinearRgba::rgb(3.2, 2.5, 1.6);
/// The red lamp on a mast, on by day too.
pub(crate) const BEACON: Lamp = Lamp {
    lumens: LAMPLIGHT * 0.2,
    always: true,
    reach: REACH,
};
pub(crate) const BEACON_COLOR: Color = Color::srgb(1.0, 0.12, 0.08);
pub(crate) const BEACON_GLOW: LinearRgba = LinearRgba::rgb(5.0, 0.25, 0.15);
/// A lantern on the sea road over the Spires, lit against the mist by day
/// too.
pub(crate) const LANTERN: Lamp = Lamp {
    lumens: LAMPLIGHT * 0.45,
    always: true,
    reach: REACH,
};
pub(crate) const LANTERN_COLOR: Color = Color::srgb(1.0, 0.68, 0.36);
pub(crate) const LANTERN_GLOW: LinearRgba = LinearRgba::rgb(4.6, 2.2, 0.8);
/// How dark it gets, as `Look::gloom` plus some of its haze and the night, where lamps
/// start to come on and where they are at their brightest.
const DUSK: (f32, f32) = (0.28, 0.45);
const HAZE_SHARE: f32 = 0.15;
/// Metres from the camera where the light of most lamps starts to fade out,
/// and where it is gone.
pub(crate) const REACH: (f32, f32) = (70.0, 110.0);
/// Steps the glow is set in, since each one uploads the materials again.
const STEPS: f32 = 32.0;

/// How far lamps are on, from 0 to 1.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LampLevel(pub f32);

/// A lamp's light at its brightest, on an entity with a `PointLight`.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Lamp {
    pub lumens: f32,
    /// On by day too.
    pub always: bool,
    /// How far from the camera its light starts to fade out, and is gone.
    pub reach: (f32, f32),
}

/// A mesh whose material glows this brightly while lamps are on. Meshes that
/// share a material must glow alike.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct LampGlass {
    pub glow: LinearRgba,
    /// Not drawn while lamps are off, as over a lens the model already has.
    pub overlay: bool,
    /// On by day too.
    pub always: bool,
}

impl LampGlass {
    /// The glass of an ordinary lamp.
    pub const WARM: Self = Self {
        glow: LAMP_GLOW,
        overlay: false,
        always: false,
    };
    pub const LANTERN: Self = Self {
        glow: LANTERN_GLOW,
        overlay: false,
        always: true,
    };
    pub const BEACON: Self = Self {
        glow: BEACON_GLOW,
        overlay: false,
        always: true,
    };

    fn shown(self, level: LampLevel) -> LinearRgba {
        self.glow * if self.always { 1.0 } else { level.0 }
    }
}

/// A prop with lamps among its children.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct LampPost;

/// The materials of `LampGlass` in use: how each glows, and the same one
/// gone out.
#[derive(Resource, Default)]
struct Glasses(Vec<Glass>);

struct Glass {
    lit: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    look: LampGlass,
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<LampLevel>()
        .init_resource::<Glasses>()
        .add_observer(put_out)
        .add_systems(
            Update,
            (set_level, (find_glass, glow).chain(), shine)
                .chain()
                .in_set(GameplaySet::Simulation)
                .run_if(in_state(AppState::InGame)),
        );
}

/// The light of `lamp`, off until `shine` finds it near.
pub(crate) fn lamp_light(lamp: Lamp, color: Color, range: f32) -> impl Bundle {
    (
        lamp,
        PointLight {
            color,
            intensity: 0.0,
            range,
            ..default()
        },
        Visibility::Hidden,
    )
}

fn set_level(weather: Res<Weather>, mut level: ResMut<LampLevel>) {
    let look = weather.look();
    let dark = look.gloom + HAZE_SHARE * look.haze + weather.day().night;
    let on = ((dark - DUSK.0) / (DUSK.1 - DUSK.0)).clamp(0.0, 1.0);
    level.set_if_neq(LampLevel((on * STEPS).round() / STEPS));
}

/// Takes note of the materials of new lamp glass.
fn find_glass(
    added: Query<(&LampGlass, &MeshMaterial3d<StandardMaterial>), Added<LampGlass>>,
    level: Res<LampLevel>,
    mut glasses: ResMut<Glasses>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (glass, material) in &added {
        if glasses.0.iter().any(|known| known.lit == material.0) {
            continue;
        }
        let Some(mut lit) = materials.get_mut(&material.0) else {
            continue;
        };
        let dark = lit.clone();
        lit.emissive = glass.shown(*level);
        // As bright on screen by day as under clouds.
        lit.emissive_exposure_weight = 0.0;
        drop(lit);
        let dark = materials.add(dark);
        glasses.0.push(Glass {
            lit: material.0.clone(),
            dark,
            look: *glass,
        });
    }
}

fn glow(
    level: Res<LampLevel>,
    glasses: Res<Glasses>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut overlays: Query<(Ref<LampGlass>, &mut Visibility)>,
) {
    for (glass, mut visibility) in &mut overlays {
        if glass.overlay && (level.is_changed() || glass.is_added()) {
            visibility.set_if_neq(if level.0 > 0.0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
    if !level.is_changed() {
        return;
    }
    for glass in &glasses.0 {
        if let Some(mut material) = materials.get_mut(&glass.lit) {
            material.emissive = glass.look.shown(*level);
        }
    }
}

/// Lights the lamps near the camera.
fn shine(
    level: Res<LampLevel>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    mut lamps: Query<(&Lamp, &GlobalTransform, &mut PointLight, &mut Visibility)>,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    let eye = camera.translation();
    for (lamp, place, mut light, mut visibility) in &mut lamps {
        let on = if lamp.always { 1.0 } else { level.0 };
        let away = place.translation().distance(eye);
        let near = ((lamp.reach.1 - away) / (lamp.reach.1 - lamp.reach.0)).clamp(0.0, 1.0);
        let intensity = lamp.lumens * on * near;
        if light.intensity != intensity {
            light.intensity = intensity;
        }
        visibility.set_if_neq(if intensity > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Puts out the lamps of a prop that no longer stands.
fn put_out(
    knocked: On<Remove<StandingProp>>,
    posts: Query<&Children, With<LampPost>>,
    lamps: Query<(), With<Lamp>>,
    glass: Query<&MeshMaterial3d<StandardMaterial>, With<LampGlass>>,
    glasses: Res<Glasses>,
    mut commands: Commands,
) {
    let Ok(children) = posts.get(knocked.entity) else {
        return;
    };
    for &child in children {
        // The whole prop may be going, with its chunk.
        if lamps.contains(child) {
            commands.entity(child).try_remove::<(Lamp, PointLight)>();
        } else if let Ok(material) = glass.get(child)
            && let Some(glass) = glasses.0.iter().find(|glass| glass.lit == material.0)
        {
            commands
                .entity(child)
                .try_remove::<LampGlass>()
                .try_insert(MeshMaterial3d(glass.dark.clone()));
        }
    }
}
