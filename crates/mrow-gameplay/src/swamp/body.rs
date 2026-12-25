//! The ghost's body: a wreck sunk in the mud under the fireflies. Its boot
//! holds the ghost's own hook, `Utility::Winch`, which the ghost does not let
//! go of while it is there.

use std::f32::consts::TAU;

use avian3d::prelude::*;
use bevy::prelude::*;
use mrow_core::state::AppState;

use super::{
    Act, Event, Staged,
    story::{Ending, Story},
    talk::Line,
};
use crate::{
    assets::{model_material, model_mesh},
    audio::{Sfx, SoundCue},
    car::Car,
    controls::{ActionInput, InputAction},
    layers::GameLayer,
    notifications::GameNotice,
    terrain::{SplitMix, TerrainHeight},
    ui_stack::UiStack,
    utilities::{Utilities, Utility},
    weather::Weather,
};

const MODEL: &str = "props/ghost-wreck.glb";
/// How near its middle the car must be (m), and how slow (m/s).
const REACH: f32 = 6.0;
const SLOW: f32 = 4.0;

/// What there is to take from the wreck.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyPrompt {
    #[default]
    None,
    Loot,
    /// The same, with the ghost looking on.
    Rob,
}

#[derive(Component)]
pub(super) struct Wreck;

pub(super) fn lay(
    commands: &mut Commands,
    server: &AssetServer,
    height: &TerrainHeight,
    spot: Vec3,
) {
    let turn = SplitMix::new(0xB0D1, spot.xz().as_ivec2()).unit() * TAU;
    let slope = Quat::from_rotation_arc(Vec3::Y, height.normal(spot.x, spot.z, 2.0));
    commands.spawn((
        Name::new("Ghost's wreck"),
        Wreck,
        Staged,
        Mesh3d(model_mesh(server, MODEL, 0)),
        MeshMaterial3d(model_material(server, MODEL)),
        Transform::from_translation(spot).with_rotation(slope * Quat::from_rotation_y(turn)),
        RigidBody::Static,
        Collider::compound(vec![(
            Vec3::Y * 0.3,
            Quat::IDENTITY,
            Collider::cuboid(1.7, 1.0, 4.0),
        )]),
        CollisionLayers::new(GameLayer::Prop, [GameLayer::Car, GameLayer::Debris]),
        DespawnOnExit::<AppState>(AppState::InGame),
    ));
}

/// Takes the hook out of the wreck the car stands at.
#[allow(clippy::too_many_arguments)]
pub(super) fn loot(
    input: ActionInput,
    ui: Res<UiStack>,
    weather: Res<Weather>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    mut story: ResMut<Story>,
    mut event: ResMut<Event>,
    mut utilities: ResMut<Utilities>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let near = car.translation.xz().distance(event.spot.xz()) < REACH && velocity.length() < SLOW;
    let prompt = match event.act {
        _ if !near => BodyPrompt::None,
        Act::Hooked | Act::Talking | Act::Errand | Act::Fighting { angry: false } => {
            BodyPrompt::Rob
        }
        Act::Left if story.open_grave(weather.tonight()).is_some() => BodyPrompt::Loot,
        _ => BodyPrompt::None,
    };
    if event.prompt != prompt {
        event.prompt = prompt;
    }
    if prompt == BodyPrompt::None
        || !ui.is_empty()
        || input.typing()
        || !input.just_pressed(InputAction::Interact)
    {
        return;
    }
    utilities.add(Utility::Winch);
    cues.write(SoundCue::at(Sfx::ChestOpen, event.spot));
    notices.write(GameNotice::GhostHook);
    story.grave = None;
    story.errand = None;
    story.ending.get_or_insert(Ending::Robbed);
    event.prompt = BodyPrompt::None;
    if prompt == BodyPrompt::Rob {
        event.enter(Act::Fighting { angry: true });
        event.talk.say(&[Line::Robbed]);
    }
}
