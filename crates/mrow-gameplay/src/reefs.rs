//! The Reefs in play: brings each coast's lighthouse and harpoon gun in as
//! the car comes near, and carries out the interact key at them. Where the
//! coasts are is up to `terrain/reefs/`; the wrecks off them are `ships.rs`.
//! `rocks.rs` shows their rock and `surf.rs` the waves that break on it.

mod harpoon;
mod lighthouse;
mod look;
mod rocks;
mod surf;

use std::collections::HashMap;

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    audio::{Sfx, SoundCue},
    camera::{flying, follow_car},
    car::Car,
    controls::{ActionInput, InputAction},
    settings::PlayerSettings,
    terrain::{Terrain, TerrainFocus, visible_range},
    ui_stack::UiStack,
};
pub(crate) use harpoon::{Manning, manned};
pub(crate) use rocks::ReefRocks;
pub(crate) use surf::ReefSurf;

/// Nothing that stands on a coast is farther than this from its middle.
const LONG: f32 = 500.0;
/// How much farther than the land is seen things are kept.
const KEEP: f32 = 60.0;
/// How near the car must be to a lighthouse and to a gun, in metres, and how
/// slow, in m/s, to use them.
const AT_LIGHT: f32 = 14.0;
const AT_GUN: f32 = 9.0;
const SLOW: f32 = 3.0;

/// What the interact key would do here on the Reefs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReefPrompt {
    #[default]
    None,
    PutOut,
    Light,
    Man,
    /// The gun is manned: how to fire and leave it.
    Manned,
}

/// The coasts that came near.
#[derive(Resource, Default)]
struct Coasts(HashMap<IVec2, Coast>);

struct Coast {
    light: Transform,
    gun: Transform,
    /// Whether the lighthouse is lit. Kept while the drive lasts.
    lit: bool,
    /// The lighthouse and the gun, while they are near.
    shown: Option<(Entity, Entity)>,
}

pub(crate) struct ReefsPlugin;

impl Plugin for ReefsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(look::plugin)
            .init_resource::<ReefRocks>()
            .init_resource::<ReefSurf>()
            .init_resource::<Coasts>()
            .init_resource::<Manning>()
            .init_resource::<ReefPrompt>()
            .add_systems(Startup, lighthouse::setup)
            .add_systems(
                OnEnter(AppState::Loading),
                (forget, rocks::forget, surf::forget),
            )
            .add_systems(
                OnExit(AppState::InGame),
                (forget, rocks::forget, surf::forget),
            )
            .add_systems(
                Update,
                (
                    (rocks::find, rocks::build, rocks::show, look::wet).chain(),
                    (surf::find, surf::show, surf::follow, surf::roll).chain(),
                )
                    .in_set(GameplaySet::Simulation)
                    .run_if(|state: Res<State<AppState>>| {
                        matches!(state.get(), AppState::Loading | AppState::InGame)
                    }),
            )
            .add_systems(
                Update,
                (surf::strike, surf::spout)
                    .after(surf::roll)
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    show,
                    interact,
                    lighthouse::burn,
                    (harpoon::aim, harpoon::fire, harpoon::fly, harpoon::pay_out).chain(),
                )
                    .chain()
                    .in_set(GameplaySet::Simulation)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                PostUpdate,
                harpoon::look
                    .after(follow_car)
                    .before(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InGame))
                    .run_if(manned)
                    .run_if(not(flying)),
            );
    }
}

fn forget(
    mut coasts: ResMut<Coasts>,
    mut manning: ResMut<Manning>,
    mut prompt: ResMut<ReefPrompt>,
) {
    *coasts = default();
    *manning = default();
    *prompt = default();
}

/// A frame at `at` whose +Z runs `way`.
fn facing(at: Vec3, way: Vec2) -> Transform {
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(way.x.atan2(way.y)))
}

fn show(
    mut coasts: ResMut<Coasts>,
    mut manning: ResMut<Manning>,
    terrain: Res<Terrain>,
    focus: Res<TerrainFocus>,
    settings: Res<PlayerSettings>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    let at = focus.0.xz();
    let view = visible_range(settings.graphics.view_chunks()).y;
    for (cell, reef) in terrain.height.biomes.reefs(at, at, view + LONG) {
        coasts.0.entry(cell).or_insert_with(|| {
            let (foot, door) = reef.lighthouse();
            let (gun, out) = reef.harpoon();
            Coast {
                light: facing(foot, door),
                gun: facing(gun, out),
                lit: true,
                shown: None,
            }
        });
    }
    for coast in coasts.0.values_mut() {
        let away = (coast.light.translation.xz().distance(at))
            .min(coast.gun.translation.xz().distance(at));
        if away > view + KEEP {
            if let Some((light, gun)) = coast.shown.take() {
                commands.entity(light).try_despawn();
                commands.entity(gun).try_despawn();
                if manning.0 == Some(gun) {
                    manning.0 = None;
                }
            }
        } else if away < view && coast.shown.is_none() {
            coast.shown = Some((
                lighthouse::build(&mut commands, &server, coast.light, coast.lit),
                harpoon::build(&mut commands, &server, coast.gun),
            ));
        }
    }
}

/// Finds what the interact key would do here, and does it when pressed.
#[allow(clippy::too_many_arguments)]
fn interact(
    // The input itself reads whether a gun is manned.
    mut hands: ParamSet<(ActionInput, ResMut<Manning>)>,
    ui: Res<UiStack>,
    race: Res<crate::GameMode>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut lights: Query<&mut lighthouse::Lighthouse>,
    mut coasts: ResMut<Coasts>,
    mut prompt: ResMut<ReefPrompt>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let at = car.translation;
    let near = |place: &Transform, reach: f32| place.translation.distance(at) < reach;
    if race.is_race() {
        prompt.set_if_neq(ReefPrompt::None);
        return;
    }
    let pressed = ui.is_empty() && hands.p0().just_pressed(InputAction::Interact);
    let mut manning = hands.p1();
    // A car that drifts off takes its driver along.
    if let Some(gun) = manning.0
        && !(coasts.0.values()).any(|coast| {
            coast.shown.is_some_and(|shown| shown.1 == gun) && near(&coast.gun, AT_GUN * 1.6)
        })
    {
        manning.0 = None;
    }
    if manning.0.is_some() {
        if pressed {
            manning.0 = None;
        }
        prompt.set_if_neq(ReefPrompt::Manned);
        return;
    }
    let mut next = ReefPrompt::None;
    if velocity.0.length() < SLOW {
        for coast in coasts.bypass_change_detection().0.values_mut() {
            let Some((light, gun)) = coast.shown else {
                continue;
            };
            if near(&coast.gun, AT_GUN) {
                next = ReefPrompt::Man;
                if pressed {
                    manning.0 = Some(gun);
                }
            } else if near(&coast.light, AT_LIGHT) {
                next = if coast.lit {
                    ReefPrompt::PutOut
                } else {
                    ReefPrompt::Light
                };
                if pressed && let Ok(mut lighthouse) = lights.get_mut(light) {
                    coast.lit = !coast.lit;
                    lighthouse.lit = coast.lit;
                    cues.write(SoundCue::at(
                        Sfx::Breaker,
                        coast.light.translation + Vec3::Y * 2.0,
                    ));
                }
            }
        }
    }
    prompt.set_if_neq(next);
}
