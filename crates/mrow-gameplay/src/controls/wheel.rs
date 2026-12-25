//! Steering wheels, read through SDL: which are plugged in, where their rim,
//! pedals and buttons are, and which axis each maker puts a pedal on.
//! `wheel/force.rs` pushes back.

pub(crate) mod force;

use std::{
    cell::RefCell,
    ffi::{CStr, c_char, c_int},
    ptr::NonNull,
};

use bevy::{
    ecs::system::NonSendMarker,
    input::{InputSystems, gamepad::GamepadButton},
    prelude::*,
};
use sdl3_sys::{
    error::SDL_GetError,
    gamepad::SDL_IsGamepad,
    init::{SDL_INIT_HAPTIC, SDL_INIT_JOYSTICK, SDL_InitSubSystem},
    joystick::*,
    stdinc::SDL_free,
};

use force::Force;

/// A pedal's first report this far from where SDL first had it corrects a
/// made-up value: Linux says 0 for an axis that has not reported yet, which
/// is one end of its travel.
const JUMP: f32 = 1.0;

const LOGITECH: u16 = 0x046d;
const THRUSTMASTER: u16 = 0x044f;

/// The wheels plugged in, as they stand this frame.
#[derive(Resource, Debug, Default)]
pub(crate) struct Wheels(pub Vec<Wheel>);

#[derive(Debug)]
pub(crate) struct Wheel {
    /// SDL's number for it, never used twice.
    pub id: u32,
    pub layout: Layout,
    pub axes: Vec<Axis>,
    buttons: Vec<bool>,
    before: Vec<bool>,
}

/// The D-pad's ways, which come after a wheel's numbered buttons.
const HAT: [(u8, GamepadButton); 4] = [
    (SDL_HAT_UP, GamepadButton::DPadUp),
    (SDL_HAT_DOWN, GamepadButton::DPadDown),
    (SDL_HAT_LEFT, GamepadButton::DPadLeft),
    (SDL_HAT_RIGHT, GamepadButton::DPadRight),
];

impl Wheel {
    /// The button at `index` of `buttons`.
    fn button(&self, index: usize) -> GamepadButton {
        let numbered = self.buttons.len() - HAT.len();
        match index.checked_sub(numbered) {
            Some(way) => HAT[way].1,
            None => GamepadButton::Other(index as u32),
        }
    }

    pub fn pressed(&self, button: GamepadButton) -> bool {
        (0..self.buttons.len()).any(|index| self.buttons[index] && self.button(index) == button)
    }

    pub fn just_pressed(&self) -> impl Iterator<Item = GamepadButton> {
        (0..self.buttons.len())
            .filter(|index| self.buttons[*index] && !self.before[*index])
            .map(|index| self.button(index))
    }
}

/// One axis, from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Axis {
    pub value: f32,
    /// Whether it moved since the wheel was plugged in.
    pub moved: bool,
    /// Whether it rests at its lower end, so pressing it counts up.
    up: bool,
}

impl Axis {
    fn at(value: f32) -> Self {
        Self {
            value,
            moved: false,
            up: value < 0.0,
        }
    }

    fn set(&mut self, value: f32) {
        if value == self.value {
            return;
        }
        if !self.moved {
            self.moved = true;
            let first = if (value - self.value).abs() > JUMP || self.value == 0.0 {
                value
            } else {
                self.value
            };
            self.up = first < 0.0;
        }
        self.value = value;
    }

    /// How far it is pressed as a pedal, from 0 to 1. `up` says whether
    /// pressing it counts up, where that is known. A pedal nobody touched
    /// is up.
    pub fn down(&self, up: Option<bool>, reverse: bool) -> f32 {
        if !self.moved {
            return 0.0;
        }
        let share = (self.value + 1.0) / 2.0;
        if up.unwrap_or(self.up) != reverse {
            share
        } else {
            1.0 - share
        }
    }
}

/// Which axes a wheel's pedals are, and which way they count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    pub accelerator: usize,
    pub brake: usize,
    /// Whether pressing a pedal counts up; `None` where it must be learnt
    /// from where it rests.
    pub up: Option<bool>,
    /// Numbers its buttons as an Xbox controller does.
    pub xbox: bool,
}

impl Layout {
    /// SDL numbers the axes in the order X, Y, Z, Rx, Ry, Rz, sliders,
    /// leaving out those a wheel lacks. Windows' drivers put the accelerator
    /// on Y, the brake on Rz and the clutch on a slider. On Linux only the
    /// Xbox wheels start with the accelerator: the others have the clutch
    /// there, if they have one.
    fn of(vendor: u16, product: u16, axes: usize) -> Self {
        let logitech = vendor == LOGITECH;
        let xbox = logitech && matches!(product, 0xc261 | 0xc262 | 0xc26d | 0xc26e | 0xc272);
        let (accelerator, brake) = if vendor == THRUSTMASTER {
            (2, 1)
        } else if cfg!(windows) || xbox || axes < 4 {
            (1, 2)
        } else {
            (2, 3)
        };
        Self {
            accelerator,
            brake,
            up: logitech.then_some(false),
            xbox,
        }
    }
}

/// An open wheel, and its motor if it has one.
struct Device {
    id: u32,
    joystick: NonNull<SDL_Joystick>,
    force: Option<Force>,
}

impl Drop for Device {
    fn drop(&mut self) {
        // The motor belongs to the joystick, so it goes first.
        self.force = None;
        // SAFETY: opened by `open` and closed only here.
        unsafe { SDL_CloseJoystick(self.joystick.as_ptr()) };
    }
}

thread_local! {
    // SDL is used from the main thread alone: every system that reaches this
    // takes `NonSendMarker`.
    static DEVICES: RefCell<Vec<Device>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Wheels>()
        .init_resource::<force::WheelForce>()
        .add_systems(PostStartup, start)
        // SDL's events are taken in by `bevy_sdl_gamepad` before
        // `InputSystems`; this reads what they changed.
        .add_systems(PreUpdate, read.after(InputSystems))
        .add_systems(PostUpdate, force::apply)
        .add_systems(Last, close.run_if(on_message::<AppExit>));
}

fn error() -> String {
    text(SDL_GetError())
}

fn text(pointer: *const c_char) -> String {
    if pointer.is_null() {
        return String::new();
    }
    // SAFETY: SDL's strings end in a NUL.
    unsafe { CStr::from_ptr(pointer) }
        .to_string_lossy()
        .into_owned()
}

/// `bevy_sdl_gamepad` has set SDL up in `PreStartup`, hints and all.
fn start(_: NonSendMarker) {
    // SAFETY: on the main thread. SDL counts how often each part is started.
    if !unsafe { SDL_InitSubSystem(SDL_INIT_JOYSTICK | SDL_INIT_HAPTIC) } {
        warn!("No force feedback: {}", error());
    }
}

/// Lets go of the wheels before SDL shuts down, so none keeps pulling.
fn close(_: NonSendMarker) {
    DEVICES.with_borrow_mut(Vec::clear);
}

pub(crate) fn read(
    _: NonSendMarker,
    mut wheels: ResMut<Wheels>,
    // Joysticks looked at already. SDL never uses a number twice.
    mut known: Local<Vec<u32>>,
) {
    DEVICES.with_borrow_mut(|devices| {
        // SAFETY: every joystick in `devices` is open.
        devices.retain(|device| unsafe { SDL_JoystickConnected(device.joystick.as_ptr()) });
        for id in plugged_in() {
            if known.contains(&id.0) {
                continue;
            }
            known.push(id.0);
            if is_wheel(id)
                && let Some((device, wheel)) = open(id)
            {
                devices.push(device);
                wheels.0.push(wheel);
            }
        }
        if wheels.0.is_empty() {
            return;
        }
        wheels
            .0
            .retain(|wheel| devices.iter().any(|device| device.id == wheel.id));
        for wheel in &mut wheels.0 {
            if let Some(device) = devices.iter().find(|device| device.id == wheel.id) {
                update(wheel, device.joystick);
            }
        }
    });
}

/// Every joystick there is.
fn plugged_in() -> Vec<SDL_JoystickID> {
    let mut count: c_int = 0;
    // SAFETY: SDL returns `count` ids, or null, which this frees.
    unsafe {
        let list = SDL_GetJoysticks(&mut count);
        if list.is_null() {
            return Vec::new();
        }
        let ids = std::slice::from_raw_parts(list, count.max(0) as usize).to_vec();
        SDL_free(list.cast());
        ids
    }
}

/// SDL knows most wheels. On Linux it also takes any of them with enough
/// buttons for a gamepad, so `pad.rs` leaves out those that are here. Others
/// are told by their name.
fn is_wheel(id: SDL_JoystickID) -> bool {
    // SAFETY: these take any id.
    let (gamepad, kind, name) = unsafe {
        (
            SDL_IsGamepad(id),
            SDL_GetJoystickTypeForID(id),
            text(SDL_GetJoystickNameForID(id)).to_lowercase(),
        )
    };
    let named = ["wheel", "racing", "driving force"];
    kind == SDL_JOYSTICK_TYPE_WHEEL || !gamepad && named.iter().any(|part| name.contains(part))
}

fn open(id: SDL_JoystickID) -> Option<(Device, Wheel)> {
    // SAFETY: an unknown id opens nothing.
    let Some(joystick) = NonNull::new(unsafe { SDL_OpenJoystick(id) }) else {
        warn!("Could not open a steering wheel: {}", error());
        return None;
    };
    let pointer = joystick.as_ptr();
    // SAFETY: the joystick is open.
    let (name, vendor, product, axes, buttons) = unsafe {
        (
            text(SDL_GetJoystickNameForID(id)),
            SDL_GetJoystickVendorForID(id),
            SDL_GetJoystickProductForID(id),
            SDL_GetNumJoystickAxes(pointer).max(0),
            SDL_GetNumJoystickButtons(pointer).max(0) as usize,
        )
    };
    let layout = Layout::of(vendor, product, axes as usize);
    let force = Force::open(joystick);
    info!(
        "{name} ({vendor:04x}:{product:04x}) is used as a steering wheel: {axes} axes, \
         {buttons} buttons, {layout:?}, {}",
        force
            .as_ref()
            .map_or("no force feedback".into(), Force::describe)
    );
    let wheel = Wheel {
        id: id.0,
        layout,
        axes: (0..axes)
            .map(|axis| Axis::at(axis_value(joystick, axis)))
            .collect(),
        buttons: vec![false; buttons + HAT.len()],
        before: vec![false; buttons + HAT.len()],
    };
    let device = Device {
        id: id.0,
        joystick,
        force,
    };
    Some((device, wheel))
}

fn axis_value(joystick: NonNull<SDL_Joystick>, axis: c_int) -> f32 {
    // SAFETY: the joystick is open.
    let value = unsafe { SDL_GetJoystickAxis(joystick.as_ptr(), axis) };
    (f32::from(value) / f32::from(i16::MAX)).clamp(-1.0, 1.0)
}

fn update(wheel: &mut Wheel, joystick: NonNull<SDL_Joystick>) {
    for (index, axis) in wheel.axes.iter_mut().enumerate() {
        axis.set(axis_value(joystick, index as c_int));
    }
    std::mem::swap(&mut wheel.before, &mut wheel.buttons);
    let numbered = wheel.buttons.len() - HAT.len();
    // SAFETY: the joystick is open; without a hat SDL says it is centred.
    let hat = unsafe { SDL_GetJoystickHat(joystick.as_ptr(), 0) };
    for (index, down) in wheel.buttons.iter_mut().enumerate() {
        *down = match index.checked_sub(numbered) {
            Some(way) => hat & HAT[way].0 != 0,
            // SAFETY: as above.
            None => unsafe { SDL_GetJoystickButton(joystick.as_ptr(), index as c_int) },
        };
    }
}
