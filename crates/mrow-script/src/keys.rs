//! Pressing the player's keys and moving the mouse for a script: the input an action is bound to
//! is reported as pressed, as if by hand, and let go a moment later. What the player does by hand
//! is dropped here, unless this run takes it (`PlayerPresence`).

use bevy::{
    ecs::message::MessageUpdateSystems,
    input::{
        ButtonState,
        gestures::{DoubleTapGesture, PanGesture, PinchGesture, RotationGesture},
        keyboard::{Key, KeyboardFocusLost, KeyboardInput, NativeKey},
        mouse::{MouseButton, MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel},
        touch::{TouchInput, TouchPhase},
    },
    picking::PickingSystems,
    prelude::*,
    window::{
        CursorEntered, CursorLeft, CursorMoved, FileDragAndDrop, Ime, PrimaryWindow, WindowEvent,
    },
};
use mrow_gameplay::controls::{Binding, InputAction, Keybinds, PlayerPresence};
use serde_json::{Value, json};

use crate::api::{Answer, in_game, number, numbers};

/// Seconds a key is down unless told otherwise.
const TAP: f32 = 0.12;

/// Inputs held down, and seconds until they are let go.
#[derive(Resource, Default)]
struct Pressed(Vec<(Binding, f32)>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Pressed>()
        .init_resource::<Told>()
        .add_systems(
            First,
            (drop_player_input.run_if(ignores_player), deliver)
                .chain()
                .after(MessageUpdateSystems)
                .before(PickingSystems::Input),
        )
        .add_systems(Last, let_go);
}

type Delivery = Box<dyn FnOnce(&mut World) + Send + Sync>;

/// Input from scripts, kept apart from the player's until the next frame
/// begins.
#[derive(Resource, Default)]
struct Told(Vec<Delivery>);

fn tell<M: Message>(world: &mut World, message: M) {
    let mut told = world.resource_mut::<Told>();
    told.0.push(Box::new(move |world| {
        world.write_message(message);
    }));
}

fn deliver(world: &mut World) {
    for delivery in std::mem::take(&mut world.resource_mut::<Told>().0) {
        delivery(world);
    }
}

fn ignores_player(presence: Res<PlayerPresence>) -> bool {
    !presence.input
}

/// Winit reports input before the frame begins, so all there is now came from
/// the player. What the window itself needs (closing, size, focus) stays.
fn drop_player_input(world: &mut World) {
    fn clear<M: Message>(world: &mut World) {
        if let Some(mut messages) = world.get_resource_mut::<Messages<M>>() {
            messages.clear();
        }
    }
    clear::<KeyboardInput>(world);
    // It would let go of keys a script holds.
    clear::<KeyboardFocusLost>(world);
    clear::<Ime>(world);
    clear::<MouseButtonInput>(world);
    clear::<MouseMotion>(world);
    clear::<MouseWheel>(world);
    clear::<CursorMoved>(world);
    clear::<CursorEntered>(world);
    clear::<CursorLeft>(world);
    clear::<TouchInput>(world);
    clear::<PinchGesture>(world);
    clear::<RotationGesture>(world);
    clear::<DoubleTapGesture>(world);
    clear::<PanGesture>(world);
    clear::<FileDragAndDrop>(world);
    // The same again for the interface, which reads nothing but input here.
    clear::<WindowEvent>(world);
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
        tell(
            world,
            KeyboardInput {
                key_code,
                logical_key: logical_key.clone(),
                state,
                text: None,
                repeat: false,
                window,
            },
        );
    }
    Ok(json!(name))
}

/// Moves the mouse, as far as `by` says in pixels.
pub fn look(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let by = (params.get("by"))
        .and_then(numbers::<2>)
        .ok_or("by must be [x, y]")?;
    tell(world, MouseMotion { delta: by.into() });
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
    tell(world, WindowEvent::CursorMoved(moved.clone()));
    tell(world, moved);
    if let Some(state) = state {
        let input = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        tell(world, WindowEvent::MouseButtonInput(input));
        tell(world, input);
    }
    if let Some(lines) = number(params, "wheel") {
        let turned = MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: lines,
            window,
            phase: TouchPhase::Moved,
        };
        tell(world, WindowEvent::MouseWheel(turned));
        tell(world, turned);
    }
    Ok(json!(true))
}

fn send(world: &mut World, binding: Binding, state: ButtonState) -> Result<(), String> {
    let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
    let window = windows.single(world).map_err(|error| error.to_string())?;
    match binding {
        Binding::Key(key_code) => {
            tell(
                world,
                KeyboardInput {
                    key_code,
                    logical_key: Key::Unidentified(NativeKey::Unidentified),
                    state,
                    text: None,
                    repeat: false,
                    window,
                },
            );
        }
        Binding::Mouse(button) => {
            tell(
                world,
                MouseButtonInput {
                    button,
                    state,
                    window,
                },
            );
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
