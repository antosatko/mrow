//! Pressing the player's keys and moving the mouse for a script: the input an action is bound to
//! is reported as pressed, as if by hand, and let go a moment later.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput, NativeKey},
        mouse::{MouseButton, MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel},
        touch::TouchPhase,
    },
    prelude::*,
    window::{CursorMoved, PrimaryWindow, WindowEvent},
};
use mrow_gameplay::controls::{Binding, InputAction, Keybinds};
use serde_json::{Value, json};

use crate::api::{Answer, in_game, number, numbers};

/// Seconds a key is down unless told otherwise.
const TAP: f32 = 0.12;

/// Inputs held down, and seconds until they are let go.
#[derive(Resource, Default)]
struct Pressed(Vec<(Binding, f32)>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Pressed>().add_systems(Last, let_go);
}

pub fn press(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let name = params.get("action").and_then(Value::as_str).unwrap_or("");
    let Some(action) = (InputAction::ALL.into_iter()).find(|action| action.save_key() == name)
    else {
        let known = InputAction::ALL.map(InputAction::save_key).join(", ");
        return Err(format!("action must be one of {known}"));
    };
    let bound = world.resource::<Keybinds>().bindings(action);
    let Some(binding) = bound.into_iter().flatten().next() else {
        return Err(format!("{name} has no key"));
    };
    send(world, binding, ButtonState::Pressed)?;
    let seconds = number(params, "seconds").unwrap_or(TAP);
    let mut pressed = world.resource_mut::<Pressed>();
    pressed.0.retain(|(other, _)| *other != binding);
    pressed.0.push((binding, seconds));
    Ok(json!(binding.label()))
}

/// Taps a key that works menus and windows, in any screen.
pub fn menu(world: &mut World, params: &Value) -> Answer {
    let name = params.get("key").and_then(Value::as_str).unwrap_or("");
    let (key_code, logical_key) = match name {
        "tab" => (KeyCode::Tab, Key::Tab),
        "enter" => (KeyCode::Enter, Key::Enter),
        "escape" => (KeyCode::Escape, Key::Escape),
        "left" => (KeyCode::ArrowLeft, Key::ArrowLeft),
        "right" => (KeyCode::ArrowRight, Key::ArrowRight),
        "up" => (KeyCode::ArrowUp, Key::ArrowUp),
        "down" => (KeyCode::ArrowDown, Key::ArrowDown),
        _ => return Err("key must be tab, enter, escape, left, right, up or down".into()),
    };
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(world).map_err(|error| error.to_string())?;
    for state in [ButtonState::Pressed, ButtonState::Released] {
        world.write_message(KeyboardInput {
            key_code,
            logical_key: logical_key.clone(),
            state,
            text: None,
            repeat: false,
            window,
        });
    }
    Ok(json!(name))
}

/// Moves the mouse, as far as `by` says in pixels.
pub fn look(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let by = (params.get("by"))
        .and_then(numbers::<2>)
        .ok_or("by must be [x, y]")?;
    world.write_message(MouseMotion { delta: by.into() });
    Ok(json!(true))
}

/// Points at a place in a menu or window, and presses or lets go there.
pub fn mouse(world: &mut World, params: &Value) -> Answer {
    let position: Vec2 = (params.get("at"))
        .and_then(numbers::<2>)
        .ok_or("at must be [x, y]")?
        .into();
    let state = match params.get("button").and_then(Value::as_str) {
        None => None,
        Some("press") => Some(ButtonState::Pressed),
        Some("release") => Some(ButtonState::Released),
        Some(_) => return Err("button must be press or release".into()),
    };
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(world).map_err(|error| error.to_string())?;
    let moved = CursorMoved {
        window,
        position,
        delta: None,
    };
    // The interface reads window events, everything else the messages.
    world.write_message(WindowEvent::CursorMoved(moved.clone()));
    world.write_message(moved);
    if let Some(state) = state {
        let input = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        world.write_message(WindowEvent::MouseButtonInput(input));
        world.write_message(input);
    }
    if let Some(lines) = number(params, "wheel") {
        let turned = MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: lines,
            window,
            phase: TouchPhase::Moved,
        };
        world.write_message(WindowEvent::MouseWheel(turned));
        world.write_message(turned);
    }
    Ok(json!(true))
}

fn send(world: &mut World, binding: Binding, state: ButtonState) -> Result<(), String> {
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(world).map_err(|error| error.to_string())?;
    match binding {
        Binding::Key(key_code) => {
            world.write_message(KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window,
            });
        }
        Binding::Mouse(button) => {
            world.write_message(MouseButtonInput {
                button,
                state,
                window,
            });
        }
    }
    Ok(())
}

fn let_go(world: &mut World) {
    let dt = world.resource::<Time<Real>>().delta_secs();
    let mut due = Vec::new();
    if world.resource::<Pressed>().0.is_empty() {
        return;
    }
    world
        .resource_mut::<Pressed>()
        .0
        .retain_mut(|(binding, left)| {
            *left -= dt;
            if *left <= 0.0 {
                due.push(*binding);
            }
            *left > 0.0
        });
    for binding in due {
        if let Err(error) = send(world, binding, ButtonState::Released) {
            warn!("A key stays down: {error}");
        }
    }
}
