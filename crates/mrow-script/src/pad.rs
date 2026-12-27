//! A controller for scripts, plugged in when first used, and what in a menu
//! the keyboard and controllers can reach.

use bevy::{
    ecs::message::MessageUpdateSystems,
    input::gamepad::{
        GamepadAxis, GamepadButton, GamepadConnection, GamepadConnectionEvent,
        RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
    },
    input_focus::{InputFocus, InputFocusVisible, tab_navigation::TabIndex},
    prelude::*,
    ui::UiGlobalTransform,
};
use mrow_gameplay::controls::PlayerPresence;
use serde_json::{Value, json};

use crate::api::{Answer, number};

/// Seconds a button is down unless told otherwise.
const TAP: f32 = 0.12;

const BUTTONS: [(&str, GamepadButton); 14] = [
    ("a", GamepadButton::South),
    ("b", GamepadButton::East),
    ("x", GamepadButton::West),
    ("y", GamepadButton::North),
    ("up", GamepadButton::DPadUp),
    ("down", GamepadButton::DPadDown),
    ("left", GamepadButton::DPadLeft),
    ("right", GamepadButton::DPadRight),
    ("lb", GamepadButton::LeftTrigger),
    ("rb", GamepadButton::RightTrigger),
    ("lt", GamepadButton::LeftTrigger2),
    ("rt", GamepadButton::RightTrigger2),
    ("start", GamepadButton::Start),
    ("select", GamepadButton::Select),
];

const AXES: [(&str, GamepadAxis); 4] = [
    ("left-x", GamepadAxis::LeftStickX),
    ("left-y", GamepadAxis::LeftStickY),
    ("right-x", GamepadAxis::RightStickX),
    ("right-y", GamepadAxis::RightStickY),
];

#[derive(Clone, Copy, PartialEq)]
enum Input {
    Button(GamepadButton),
    Axis(GamepadAxis),
}

/// The controller, and its inputs held with the seconds left. What was asked
/// for is sent as the next frame begins.
#[derive(Resource, Default)]
struct ScriptPad {
    entity: Option<Entity>,
    asked: Vec<(Input, f32)>,
    held: Vec<(Input, f32)>,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<ScriptPad>()
        .add_systems(First, work.after(MessageUpdateSystems));
}

pub fn pad(world: &mut World, params: &Value) -> Answer {
    let seconds = number(params, "seconds").unwrap_or(TAP);
    let name = |key| params.get(key).and_then(Value::as_str);
    let input = if let Some(wanted) = name("button") {
        let found = BUTTONS.iter().find(|(name, _)| *name == wanted);
        let known = BUTTONS.map(|(name, _)| name).join(", ");
        let (_, button) = found.ok_or(format!("button must be one of {known}"))?;
        (Input::Button(*button), 1.0)
    } else if let Some(wanted) = name("axis") {
        let found = AXES.iter().find(|(name, _)| *name == wanted);
        let known = AXES.map(|(name, _)| name).join(", ");
        let (_, axis) = found.ok_or(format!("axis must be one of {known}"))?;
        (Input::Axis(*axis), number(params, "value").unwrap_or(1.0))
    } else {
        return Err("name a button or an axis".into());
    };
    world.resource_mut::<PlayerPresence>().pads_unfocused = true;
    let mut pad = world.resource_mut::<ScriptPad>();
    pad.asked.push(input);
    pad.held.retain(|(other, _)| *other != input.0);
    pad.held.push((input.0, seconds));
    Ok(json!(true))
}

fn work(
    time: Res<Time<Real>>,
    mut pad: ResMut<ScriptPad>,
    mut commands: Commands,
    mut connections: MessageWriter<GamepadConnectionEvent>,
    mut raw: MessageWriter<RawGamepadEvent>,
) {
    let entity = match pad.entity {
        Some(entity) => entity,
        None if pad.asked.is_empty() => return,
        None => {
            // It is there from the next frame on.
            let entity = commands.spawn_empty().id();
            connections.write(GamepadConnectionEvent::new(
                entity,
                GamepadConnection::Connected {
                    name: "Script".into(),
                    vendor_id: None,
                    product_id: None,
                },
            ));
            pad.entity = Some(entity);
            return;
        }
    };
    let mut send = |input, value| {
        raw.write(match input {
            Input::Button(button) => {
                RawGamepadButtonChangedEvent::new(entity, button, value).into()
            }
            Input::Axis(axis) => RawGamepadAxisChangedEvent::new(entity, axis, value).into(),
        });
    };
    let asked = std::mem::take(&mut pad.asked);
    for (input, value) in &asked {
        send(*input, *value);
    }
    let dt = time.delta_secs();
    pad.held.retain_mut(|(input, left)| {
        if asked.iter().any(|(new, _)| new == input) {
            return true;
        }
        *left -= dt;
        if *left <= 0.0 {
            send(*input, 0.0);
        }
        *left > 0.0
    });
}

/// What has focus, and every control that could have it, by its place in
/// the window.
pub fn focus(world: &mut World, _params: &Value) -> Answer {
    let focused = world.resource::<InputFocus>().get();
    let outlined = world.resource::<InputFocusVisible>().0;
    let mut query = world.query::<(
        Entity,
        &TabIndex,
        &InheritedVisibility,
        &UiGlobalTransform,
        &ComputedNode,
    )>();
    let found: Vec<_> = query
        .iter(world)
        .filter(|(_, index, visible, _, node)| {
            index.0 >= 0 && visible.get() && node.size.min_element() > 0.0
        })
        .map(|(entity, _, _, transform, node)| {
            let scale = node.inverse_scale_factor;
            (entity, transform.translation * scale, node.size * scale)
        })
        .collect();
    let controls: Vec<Value> = found
        .into_iter()
        .map(|(entity, at, size)| {
            json!({
                "id": entity.to_bits().to_string(),
                "text": words(world, entity),
                "at": [at.x.round(), at.y.round()],
                "size": [size.x.round(), size.y.round()],
            })
        })
        .collect();
    Ok(json!({
        "focus": focused.map(|entity| entity.to_bits().to_string()),
        "text": focused.map(|entity| words(world, entity)),
        "outlined": outlined,
        "controls": controls,
    }))
}

/// The text on a control.
fn words(world: &World, entity: Entity) -> String {
    let mut open = vec![entity];
    let mut said: Vec<&str> = Vec::new();
    while let Some(entity) = open.pop() {
        if let Some(text) = world.get::<Text>(entity)
            && !text.0.is_empty()
        {
            said.push(&text.0);
        }
        if let Some(children) = world.get::<Children>(entity) {
            open.extend(children.iter().rev());
        }
    }
    said.join(" ").chars().take(60).collect()
}
