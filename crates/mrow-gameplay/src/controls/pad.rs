//! Game controllers and steering wheels: how far each action is pressed on
//! them this frame, and which kind the player last used.
//!
//! SDL reads both. Controllers arrive as Bevy's `Gamepad`s through
//! `bevy_sdl_gamepad`, wheels through `wheel.rs`. A pad and a wheel each have one input per `InputAction`
//! (`pad/binds.rs`), kept in `Keybinds` beside the keys. Wheels bind only
//! what can be reached with both hands on the rim; looking around, the free
//! camera and typing stay with the other devices. The Start button is fixed:
//! it opens the game menu.

mod binds;

use bevy::{
    input::{
        InputSystems,
        gamepad::{Gamepad, GamepadAxis, GamepadButton, GamepadInput, GamepadSettings},
    },
    platform::collections::HashMap,
    prelude::*,
};
use bevy_sdl_gamepad::{SdlGamepad, SdlGamepadPlugin};

use binds::{ACTIONS, wheel_axis, wheel_button};
pub use binds::{PadBinds, PadInput};

use super::{InputAction, Keybinds, PlayerPresence, presence::player_has_input, wheel::Wheels};
use crate::settings::PlayerSettings;

/// A stick's dead zone, and its response: finer near the middle.
const DEAD_ZONE: f32 = 0.1;
const LOOK_CURVE: f32 = 1.8;
/// The share of a pedal's travel that does nothing, and by which it is fully
/// pressed: many never report their last bit.
const PEDAL: (f32, f32) = (0.03, 0.92);
/// How far an analog input counts as pressed, and as let go again.
const PRESSED: f32 = 0.5;
const RELEASED: f32 = 0.4;
/// The stick moves through menus past this.
const MENU_STICK: f32 = 0.6;
/// How far an action must change for its device to be the one in use.
const ACTIVE: f32 = 0.05;
/// The number of the button that opens the game menu on a wheel.
const WHEEL_START: u32 = 9;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadKind {
    #[default]
    Pad,
    Wheel,
}

impl PadKind {
    pub const ALL: [Self; 2] = [Self::Pad, Self::Wheel];

    /// The start of its lines in `keybinds.txt`. Lines that start `wheel-`
    /// are from before SDL, which numbers a wheel's inputs differently.
    const fn save_key(self) -> &'static str {
        match self {
            Self::Pad => "pad",
            Self::Wheel => "sdl-wheel",
        }
    }
}

/// The kind of controller in use, or none while the player last used the
/// keyboard or mouse. Prompts name its buttons.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivePad(pub Option<PadKind>);

/// What the menu buttons do this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadMenu {
    /// The way held on the D-pad or stick; +y is down.
    pub way: IVec2,
    pub confirm: bool,
    pub back: bool,
    /// The game menu's button.
    pub start: bool,
    /// How far the right stick is pushed down, to scroll with.
    pub scroll: f32,
}

/// How far each action is pressed on the connected controllers together.
#[derive(Resource, Debug, Default)]
pub struct Pads {
    values: [f32; ACTIONS],
    held: [bool; ACTIONS],
    before: [bool; ACTIONS],
    look: Vec2,
    menu: PadMenu,
    /// Values when a controller was last found to be in use.
    seen: [f32; ACTIONS],
    axes: Vec<(Source, PadKind, GamepadAxis, f32)>,
    pressed: Vec<(PadKind, GamepadButton)>,
    /// Frames for which key presses may be this controller's own.
    typing: u8,
}

/// A connected device: a controller's entity or a wheel's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Source {
    Pad(Entity),
    Wheel(u32),
}

/// Where the axes stood when a capture began.
#[derive(Clone, Debug, Default)]
pub struct PadCapture(HashMap<(Source, GamepadAxis), f32>);

impl PadCapture {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Pads {
    pub(super) fn value(&self, action: InputAction) -> f32 {
        self.values[action.index()]
    }

    pub(super) fn held(&self, action: InputAction) -> bool {
        self.held[action.index()]
    }

    pub(super) fn was_held(&self, action: InputAction) -> bool {
        self.before[action.index()]
    }

    /// The right stick; +y is down.
    pub(super) fn look(&self) -> Vec2 {
        self.look
    }

    /// What the menu buttons did, for whoever acts on it.
    pub fn take_menu(&mut self) -> PadMenu {
        std::mem::take(&mut self.menu)
    }

    /// Whether no button was pressed this frame.
    pub fn quiet(&self) -> bool {
        self.pressed.is_empty()
    }

    /// Says the keys pressed next come from the controller's menu buttons,
    /// not from the keyboard.
    pub fn types_keys(&mut self) {
        self.typing = 2;
    }

    /// The first button pressed or axis moved since `capture` began.
    pub fn captured(&self, capture: &mut PadCapture) -> Option<(PadKind, PadInput)> {
        if let Some((kind, button)) = self.pressed.first() {
            return Some((*kind, PadInput::Button(*button)));
        }
        for &(source, kind, axis, value) in &self.axes {
            let steers = kind == PadKind::Pad || axis == GamepadAxis::LeftStickX;
            let from = *capture.0.entry((source, axis)).or_insert(value);
            if (value - from).abs() > PRESSED {
                let input = if steers {
                    PadInput::Stick(axis, value > from)
                } else {
                    PadInput::Pedal(axis, value > from)
                };
                return Some((kind, input));
            }
        }
        None
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((SdlGamepadPlugin::default(), super::wheel::plugin))
        .init_resource::<Pads>()
        .init_resource::<ActivePad>()
        .init_resource::<PlayerPresence>()
        .init_resource::<super::Asked>()
        .add_systems(
            PreUpdate,
            (tune, sample.run_if(player_has_input))
                .chain()
                .after(InputSystems)
                .after(super::wheel::read),
        );
}

/// The dead zones here are finer than Bevy's.
fn tune(mut added: Query<&mut GamepadSettings, Added<Gamepad>>) {
    for mut settings in &mut added {
        let axes = &mut settings.default_axis_settings;
        axes.set_deadzone_upperbound(0.0);
        axes.set_deadzone_lowerbound(0.0);
        axes.set_threshold(0.0005);
    }
}

/// `value` past the dead zone, from 0 to 1.
fn past(value: f32, zone: f32) -> f32 {
    ((value - zone) / (1.0 - zone)).clamp(0.0, 1.0)
}

impl Pads {
    fn begin(&mut self) {
        self.before = self.held;
        self.values = [0.0; ACTIONS];
        self.look = Vec2::ZERO;
        self.menu = PadMenu::default();
        self.axes.clear();
        self.pressed.clear();
    }

    /// Takes how far each action is pressed on one device, and says whether
    /// that shows the device in use.
    fn press(&mut self, value: impl Fn(InputAction) -> f32) -> bool {
        let mut busy = false;
        for action in InputAction::ALL {
            let value = value(action);
            let index = action.index();
            busy |= (value - self.seen[index]).abs() > ACTIVE && value > 0.0;
            self.values[index] = self.values[index].max(value);
        }
        busy
    }

    fn read_pad(&mut self, entity: Entity, gamepad: &Gamepad, binds: &PadBinds) -> bool {
        let kind = PadKind::Pad;
        let axis = |axis| gamepad.get_unclamped(axis).unwrap_or(0.0);
        for input in gamepad.get_analog_axes() {
            if let GamepadInput::Axis(found) = input {
                let source = Source::Pad(entity);
                self.axes.push((source, kind, *found, axis(*found)));
            }
        }
        let first = self.pressed.len();
        let pressed = gamepad.get_just_pressed();
        self.pressed.extend(pressed.map(|button| (kind, *button)));
        let mut busy = self.pressed.len() > first;
        busy |= self.press(|action| match binds.get(kind, action) {
            Some(PadInput::Button(button)) => {
                let down = f32::from(u8::from(gamepad.pressed(button)));
                gamepad.get(button).unwrap_or(0.0).max(down)
            }
            Some(PadInput::Stick(found, true)) => past(axis(found), DEAD_ZONE),
            Some(PadInput::Stick(found, false)) => past(-axis(found), DEAD_ZONE),
            _ => 0.0,
        });

        let menu = &mut self.menu;
        menu.start |= gamepad.just_pressed(GamepadButton::Start);
        menu.confirm |= gamepad.just_pressed(GamepadButton::South);
        menu.back |= gamepad.just_pressed(GamepadButton::East);
        let stick = Vec2::new(
            axis(GamepadAxis::LeftStickX),
            -axis(GamepadAxis::LeftStickY),
        );
        let mut way = dpad(|button| gamepad.pressed(button));
        if way == IVec2::ZERO && stick.length() > MENU_STICK {
            way = if stick.x.abs() > stick.y.abs() {
                IVec2::new(stick.x.signum() as i32, 0)
            } else {
                IVec2::new(0, stick.y.signum() as i32)
            };
        }
        if way != IVec2::ZERO {
            menu.way = way;
        }
        let look = Vec2::new(
            axis(GamepadAxis::RightStickX),
            -axis(GamepadAxis::RightStickY),
        );
        let pushed = past(look.length(), DEAD_ZONE).powf(LOOK_CURVE);
        self.look += look.normalize_or_zero() * pushed;
        self.menu.scroll = self.look.y;
        busy || pushed > ACTIVE
    }

    fn read_wheel(&mut self, wheel: &super::wheel::Wheel, binds: &PadBinds, reverse: bool) -> bool {
        let kind = PadKind::Wheel;
        let index = |axis| match axis {
            GamepadAxis::Other(n) => n as usize,
            _ => 0,
        };
        for (n, axis) in wheel.axes.iter().enumerate() {
            // Until it moves, a pedal may not have said where it rests.
            if n == 0 || axis.moved {
                let source = Source::Wheel(wheel.id);
                self.axes
                    .push((source, kind, wheel_axis(n as u32), axis.value));
            }
        }
        let first = self.pressed.len();
        self.pressed
            .extend(wheel.just_pressed().map(|button| (kind, button)));
        let mut busy = self.pressed.len() > first;
        let pedal = |n: usize, up: Option<bool>| {
            let down = wheel.axes.get(n).map_or(0.0, |axis| axis.down(up, reverse));
            ((down - PEDAL.0) / (PEDAL.1 - PEDAL.0)).clamp(0.0, 1.0)
        };
        let layout = wheel.layout;
        busy |= self.press(|action| match binds.get(kind, action) {
            None => 0.0,
            Some(PadInput::Button(button)) => f32::from(u8::from(wheel.pressed(button))),
            Some(PadInput::Stick(axis, up)) => {
                let value = wheel.axes.get(index(axis)).map_or(0.0, |axis| axis.value);
                (if up { value } else { -value }).clamp(0.0, 1.0)
            }
            Some(PadInput::Pedal(axis, up)) => pedal(index(axis), Some(up)),
            Some(PadInput::Accelerator) => pedal(layout.accelerator, layout.up),
            Some(PadInput::BrakePedal) => pedal(layout.brake, layout.up),
        });

        let down = |n| {
            let button = wheel_button(n);
            wheel.just_pressed().any(|pressed| pressed == button)
        };
        let menu = &mut self.menu;
        menu.start |= down(WHEEL_START);
        menu.confirm |= down(0);
        // Xbox wheels number B second, the others circle third.
        menu.back |= down(if layout.xbox { 1 } else { 2 });
        let way = dpad(|button| wheel.pressed(button));
        if way != IVec2::ZERO {
            menu.way = way;
        }
        busy
    }
}

/// The way a D-pad is held; +y is down.
fn dpad(pressed: impl Fn(GamepadButton) -> bool) -> IVec2 {
    let held = |button| i32::from(pressed(button));
    IVec2::new(
        held(GamepadButton::DPadRight) - held(GamepadButton::DPadLeft),
        held(GamepadButton::DPadDown) - held(GamepadButton::DPadUp),
    )
}

fn sample(
    gamepads: Query<(Entity, &Gamepad, Option<&SdlGamepad>)>,
    wheels: Res<Wheels>,
    keybinds: Res<Keybinds>,
    settings: Res<PlayerSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pads: ResMut<Pads>,
    mut active: ResMut<ActivePad>,
) {
    let pads = &mut *pads;
    pads.begin();
    let mut used = None;
    for (entity, gamepad, sdl) in &gamepads {
        // SDL may take a wheel for a gamepad too.
        if sdl.is_some_and(|sdl| wheels.0.iter().any(|wheel| wheel.id == sdl.instance_id())) {
            continue;
        }
        if pads.read_pad(entity, gamepad, &keybinds.pads) {
            used = Some(PadKind::Pad);
        }
    }
    for wheel in &wheels.0 {
        if pads.read_wheel(wheel, &keybinds.pads, settings.reverse_pedals) {
            used = Some(PadKind::Wheel);
        }
    }
    for index in 0..ACTIONS {
        let enough = if pads.held[index] { RELEASED } else { PRESSED };
        pads.held[index] = pads.values[index] > enough;
        pads.seen[index] = pads.seen[index].min(pads.values[index]);
    }

    if used.is_some() {
        pads.seen = pads.values;
        active.set_if_neq(ActivePad(used));
    } else if pads.typing == 0
        && (keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some())
    {
        active.set_if_neq(ActivePad(None));
    }
    pads.typing = pads.typing.saturating_sub(1);
}
