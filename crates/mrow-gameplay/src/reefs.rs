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
    notifications::GameNotice,
    settings::PlayerSettings,
    terrain::{Terrain, TerrainFocus, visible_range},
    ui_stack::UiStack,
    visits::Visits,
    weather::Weather,
};
pub(crate) use harpoon::{Haul, Manning, manned};
pub(crate) use lighthouse::cone as beam_cone;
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
/// How dark it must be for the lighthouses to be lit, as `Day::night`.
const DARK: f32 = 0.5;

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
pub(crate) struct Coasts(HashMap<IVec2, Coast>);

struct Coast {
    light: Transform,
    gun: Transform,
    /// Whether the lighthouse is lit.
    lit: bool,
    /// What its beam is held on instead of sweeping; nobody puts it out then.
    held: Option<Vec3>,
    /// Where the pier leaves the beach, and its way out.
    pier: (Vec2, Vec2),
    /// The lighthouse and the gun, while they are near.
    shown: Option<(Entity, Entity)>,
}

pub(crate) struct ReefsPlugin;

impl Plugin for ReefsPlugin {
    fn build(&self, app: &mut App) {
        crate::graphics::redraw_with_mirrors::<look::RockMaterial>(app);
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
                    (keep, show, hold).chain(),
                    interact,
                    lighthouse::burn,
                    (
                        harpoon::aim,
                        harpoon::fire,
                        harpoon::fly,
                        harpoon::haul,
                        harpoon::pay_out,
                    )
                        .chain(),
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

impl Coasts {
    /// Whether the light of the coast in `cell` is out.
    pub(crate) fn dark(&self, cell: IVec2) -> bool {
        self.0.get(&cell).is_some_and(|coast| !coast.lit)
    }

    /// The coast whose pier `at` is on, out over the water.
    pub(crate) fn on_pier(&self, at: Vec3) -> Option<IVec2> {
        self.0.iter().find_map(|(cell, coast)| {
            let (root, way) = coast.pier;
            let off = at.xz() - root;
            let long = coast.gun.translation.xz().distance(root);
            let along = off.dot(way);
            let aside = off.perp_dot(way).abs();
            let on = (12.0..long + 8.0).contains(&along) && aside < 9.0;
            on.then_some(*cell)
        })
    }

    /// Where the lighthouse of a coast stands.
    pub(crate) fn light(&self, cell: IVec2) -> Option<Vec3> {
        Some(self.0.get(&cell)?.light.translation)
    }

    /// Holds the beam of a coast's lighthouse on a point, or lets it sweep.
    pub(crate) fn shine_on(&mut self, cell: IVec2, at: Option<Vec3>) {
        if let Some(coast) = self.0.get_mut(&cell) {
            coast.held = at;
        }
    }

    /// Where the harpoon gun of a coast stands, facing out along its +Z.
    pub(crate) fn gun(&self, cell: IVec2) -> Option<Transform> {
        Some(self.0.get(&cell)?.gun)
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
    weather: Res<Weather>,
    mut commands: Commands,
) {
    let night = weather.day().night > DARK;
    let at = focus.0.xz();
    let view = visible_range(settings.graphics.view_chunks()).y;
    for (cell, reef) in terrain.height.biomes.reefs(at, at, view + LONG) {
        coasts.0.entry(cell).or_insert_with(|| {
            let (foot, door) = reef.lighthouse();
            let (gun, out) = reef.harpoon();
            Coast {
                light: facing(foot, door),
                gun: facing(gun, out),
                lit: night,
                held: None,
                pier: reef.pier(),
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

/// Someone lights every lighthouse at dusk and puts it out at dawn, whatever
/// the player did to it before.
fn keep(
    weather: Res<Weather>,
    mut before: Local<Option<bool>>,
    mut coasts: ResMut<Coasts>,
    mut lights: Query<&mut lighthouse::Lighthouse>,
) {
    let night = weather.day().night > DARK;
    if before.replace(night).is_none_or(|before| before == night) {
        return;
    }
    for coast in coasts.0.values_mut() {
        coast.lit = night;
    }
    for mut light in &mut lights {
        light.lit = night;
    }
}

/// Turns beams that are held on something there.
fn hold(coasts: Res<Coasts>, mut lights: Query<&mut lighthouse::Lighthouse>) {
    for coast in coasts.0.values() {
        let Some((light, _)) = coast.shown else {
            continue;
        };
        let Ok(mut lighthouse) = lights.get_mut(light) else {
            continue;
        };
        let held = coast.held.map(|at| {
            let to = coast.light.rotation.inverse() * (at - coast.light.translation);
            (-to.x).atan2(-to.z)
        });
        if lighthouse.held != held {
            lighthouse.held = held;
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
    (weather, visits): (Res<Weather>, Res<Visits>),
    mut notices: MessageWriter<GameNotice>,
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
        for (&cell, coast) in &mut coasts.bypass_change_detection().0 {
            let Some((light, gun)) = coast.shown else {
                continue;
            };
            if near(&coast.gun, AT_GUN) {
                next = ReefPrompt::Man;
                if pressed {
                    manning.0 = Some(gun);
                }
            } else if near(&coast.light, AT_LIGHT) && coast.held.is_none() {
                next = if coast.lit {
                    ReefPrompt::PutOut
                } else {
                    ReefPrompt::Light
                };
                if pressed && let Ok(mut lighthouse) = lights.get_mut(light) {
                    coast.lit = !coast.lit;
                    if !coast.lit
                        && race.has_enemies()
                        && weather.day().night > DARK
                        && !visits.laid(cell, weather.tonight())
                        && !visits.rested(cell)
                    {
                        notices.write(GameNotice::Dark);
                    }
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
