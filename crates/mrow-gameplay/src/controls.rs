//! Rebindable controls. Gameplay and UI read input through `ActionInput`
//! instead of naming keys, so the keybinds menu can change them.
//!
//! Each `InputAction` has a primary and a secondary binding, either a key or
//! a mouse button. Escape stays fixed and is not listed here: it opens the
//! game menu, closes windows, and cancels a rebind. The left mouse button
//! is bindable and still clicks the interface. Bindings are saved to
//! `keybinds.txt` whenever they change and loaded at startup.
//!
//! Controllers and wheels have inputs of their own for the same actions
//! (`pad.rs`), saved to the same file.
//!
//! While a text field has keyboard focus, key bindings are ignored so typing
//! does not trigger actions; mouse bindings still work.

mod names;
pub(crate) mod pad;
pub(crate) mod wheel;

use bevy::{ecs::system::SystemParam, input_focus::InputFocus, prelude::*, text::EditableText};
use mrow_core::storage::{DataFile, Storage};

use crate::{
    camera::{Freecam, LOOK_SENSITIVITY},
    reefs::Manning,
};
use names::{KEY_NAMES, MOUSE_NAMES};
pub use pad::{ActivePad, PadBinds, PadCapture, PadInput, PadKind, PadMenu, Pads};

/// How fast the right stick, fully pushed, turns the view, in radians a
/// second.
const LOOK_RATE: f32 = 2.8;

/// A player action that can be bound to keys or mouse buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputAction {
    Accelerate,
    /// Brakes while rolling forward, reverses once stopped.
    Brake,
    SteerLeft,
    SteerRight,
    Handbrake,
    /// Puts the car back on its wheels where it is.
    ResetCar,
    /// Cycles the chase, far chase, and hood cameras.
    CameraView,
    /// Lets the camera fly free of the car, or puts it back.
    Freecam,
    /// Sinks the free camera; the handbrake raises it.
    FreecamDown,
    /// Zooms in for precise aiming while held.
    Aim,
    /// Fires the gun.
    FireMain,
    /// Puts the next gun the player owns on the car.
    SwitchGun,
    /// Works the front or side utility.
    UseFront,
    /// Works the back utility.
    UseBack,
    /// Trades or repairs at the place the car is in.
    Interact,
    /// Say yes or no to what someone asks of the player.
    Accept,
    Decline,
    /// Guides the way to the next kind of place, then off.
    Navigate,
    /// Takes a photo for the journal.
    TakePhoto,
    /// Opens and closes the journal.
    Journal,
    /// Opens and closes the gun-building window.
    GunBuilding,
    /// Opens and closes the developer console.
    Console,
    /// Closes the topmost window.
    Back,
    Pause,
    SaveAndQuit,
}

/// Whether someone waits for the player to accept or decline.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked(pub bool);

/// Where an action is used. An input drives at most one action in each
/// context, so an interface modifier can share a key with a world action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionContext {
    World,
    Interface,
}

impl InputAction {
    /// Every action, in the order the keybinds menu lists them.
    pub const ALL: [Self; 25] = [
        Self::Accelerate,
        Self::Brake,
        Self::SteerLeft,
        Self::SteerRight,
        Self::Handbrake,
        Self::ResetCar,
        Self::CameraView,
        Self::Freecam,
        Self::FreecamDown,
        Self::Aim,
        Self::FireMain,
        Self::SwitchGun,
        Self::UseFront,
        Self::UseBack,
        Self::Interact,
        Self::Accept,
        Self::Decline,
        Self::Navigate,
        Self::TakePhoto,
        Self::Journal,
        Self::GunBuilding,
        Self::Console,
        Self::Back,
        Self::Pause,
        Self::SaveAndQuit,
    ];

    pub const fn context(self) -> ActionContext {
        match self {
            // Back only acts while a window is open, so it can share an
            // input (right mouse) with a driving action.
            Self::Back => ActionContext::Interface,
            _ => ActionContext::World,
        }
    }

    /// Stable id, used in `keybinds.txt` and for the `{key-<id>}` strings
    /// argument naming the action's key.
    pub const fn save_key(self) -> &'static str {
        match self {
            Self::Accelerate => "accelerate",
            Self::Brake => "brake",
            Self::SteerLeft => "steer-left",
            Self::SteerRight => "steer-right",
            Self::Handbrake => "handbrake",
            Self::ResetCar => "reset-car",
            Self::CameraView => "camera-view",
            Self::Freecam => "freecam",
            Self::FreecamDown => "freecam-down",
            Self::Aim => "aim",
            Self::FireMain => "fire-main",
            Self::SwitchGun => "switch-gun",
            Self::UseFront => "use-front",
            Self::UseBack => "use-back",
            Self::Interact => "interact",
            Self::Accept => "accept",
            Self::Decline => "decline",
            Self::Navigate => "navigate",
            Self::TakePhoto => "take-photo",
            Self::Journal => "journal",
            Self::GunBuilding => "gun-building",
            Self::Console => "console",
            Self::Back => "back",
            Self::Pause => "pause",
            Self::SaveAndQuit => "save-and-quit",
        }
    }

    /// Whether the player can still do it while the camera flies free; the
    /// rest of the world's keys fly it (`camera/freecam.rs`).
    const fn works_in_freecam(self) -> bool {
        matches!(
            self,
            Self::Freecam
                | Self::TakePhoto
                | Self::Journal
                | Self::Console
                | Self::Back
                | Self::Pause
                | Self::SaveAndQuit
        )
    }

    /// Whether it works for the car while a harpoon gun is manned.
    const fn works_at_gun(self) -> bool {
        matches!(
            self,
            Self::Interact
                | Self::TakePhoto
                | Self::Journal
                | Self::Console
                | Self::Back
                | Self::Pause
                | Self::SaveAndQuit
        )
    }

    /// Whether it answers a question (`Asked`).
    const fn answers(self) -> bool {
        matches!(self, Self::Accept | Self::Decline)
    }

    const fn index(self) -> usize {
        self as usize
    }

    /// Actions the game cannot be played without. The keybinds menu warns
    /// while one of them has no binding.
    pub const fn is_essential(self) -> bool {
        matches!(
            self,
            Self::Accelerate | Self::Brake | Self::SteerLeft | Self::SteerRight | Self::ResetCar
        )
    }

    const fn defaults(self) -> [Option<Binding>; 2] {
        use Binding::{Key, Mouse};
        match self {
            Self::Accelerate => [Some(Key(KeyCode::KeyW)), Some(Key(KeyCode::ArrowUp))],
            Self::Brake => [Some(Key(KeyCode::KeyS)), Some(Key(KeyCode::ArrowDown))],
            Self::SteerLeft => [Some(Key(KeyCode::KeyA)), Some(Key(KeyCode::ArrowLeft))],
            Self::SteerRight => [Some(Key(KeyCode::KeyD)), Some(Key(KeyCode::ArrowRight))],
            Self::Handbrake => [Some(Key(KeyCode::Space)), None],
            Self::ResetCar => [Some(Key(KeyCode::KeyR)), None],
            Self::CameraView => [Some(Key(KeyCode::KeyC)), None],
            Self::Freecam => [Some(Key(KeyCode::KeyH)), None],
            Self::FreecamDown => [Some(Key(KeyCode::KeyZ)), None],
            Self::Aim => [Some(Key(KeyCode::ControlLeft)), Some(Key(KeyCode::KeyV))],
            Self::FireMain => [Some(Mouse(MouseButton::Left)), Some(Key(KeyCode::KeyF))],
            Self::SwitchGun => [Some(Key(KeyCode::KeyX)), None],
            Self::UseFront => [Some(Key(KeyCode::ShiftLeft)), Some(Key(KeyCode::KeyQ))],
            Self::UseBack => [Some(Mouse(MouseButton::Right)), Some(Key(KeyCode::KeyG))],
            Self::Interact => [Some(Key(KeyCode::KeyE)), None],
            Self::Accept => [Some(Key(KeyCode::KeyY)), None],
            Self::Decline => [Some(Key(KeyCode::KeyU)), None],
            Self::Navigate => [Some(Key(KeyCode::KeyN)), None],
            Self::TakePhoto => [Some(Key(KeyCode::KeyT)), None],
            Self::Journal => [Some(Key(KeyCode::KeyJ)), None],
            Self::GunBuilding => [Some(Key(KeyCode::Tab)), Some(Key(KeyCode::KeyB))],
            Self::Console => [Some(Key(KeyCode::Backquote)), Some(Key(KeyCode::F1))],
            Self::Back => [Some(Mouse(MouseButton::Right)), None],
            Self::Pause => [Some(Key(KeyCode::KeyP)), None],
            // Unbound by default so it cannot be triggered by accident.
            Self::SaveAndQuit => [None, None],
        }
    }
}

/// One input that can trigger an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Binding {
    Key(KeyCode),
    Mouse(MouseButton),
}

impl Binding {
    /// Whether this input can be bound. Escape is reserved, and only keys
    /// with a name in `KEY_NAMES` are offered. The left mouse button can be
    /// bound; it still clicks the interface while a window is open.
    pub fn is_bindable(self) -> bool {
        match self {
            Self::Key(key) => key != KeyCode::Escape && key_name(key).is_some(),
            Self::Mouse(button) => mouse_name(button).is_some(),
        }
    }

    /// Short player-facing name, such as "W", "Left Shift", or "Right mouse".
    pub fn label(self) -> &'static str {
        match self {
            Self::Key(key) => key_name(key).map_or("Unknown key", |(_, label)| label),
            Self::Mouse(button) => mouse_name(button).map_or("Mouse button", |(_, label)| label),
        }
    }

    /// The input's kind (`key` or `mouse`) and stable id (`space`, `right`),
    /// as in the keybinds file. The UI names inputs by it.
    pub fn id(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Key(key) => key_name(key).map(|(id, _)| ("key", id)),
            Self::Mouse(button) => mouse_name(button).map(|(id, _)| ("mouse", id)),
        }
    }

    fn save_value(self) -> Option<String> {
        match self {
            Self::Key(key) => key_name(key).map(|(id, _)| format!("key:{id}")),
            Self::Mouse(button) => mouse_name(button).map(|(id, _)| format!("mouse:{id}")),
        }
    }

    fn parse(value: &str) -> Option<Self> {
        let (kind, id) = value.split_once(':')?;
        match kind {
            "key" => KEY_NAMES
                .iter()
                .find(|(_, name, _)| *name == id)
                .map(|(key, _, _)| Self::Key(*key)),
            "mouse" => MOUSE_NAMES
                .iter()
                .find(|(_, name, _)| *name == id)
                .map(|(button, _, _)| Self::Mouse(*button)),
            _ => None,
        }
        .filter(|binding| binding.is_bindable())
    }
}

fn key_name(key: KeyCode) -> Option<(&'static str, &'static str)> {
    KEY_NAMES
        .iter()
        .find(|(candidate, _, _)| *candidate == key)
        .map(|(_, id, label)| (*id, *label))
}

fn mouse_name(button: MouseButton) -> Option<(&'static str, &'static str)> {
    MOUSE_NAMES
        .iter()
        .find(|(candidate, _, _)| *candidate == button)
        .map(|(_, id, label)| (*id, *label))
}

/// Where an assigned input was bound before, and what that place got in
/// exchange (`Keybinds::assign`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swap {
    pub action: InputAction,
    pub slot: usize,
    /// The input the assigned slot held before, now bound here; `None` leaves
    /// this slot empty.
    pub replacement: Option<Binding>,
}

/// Version written to `keybinds.txt`. Until version 2 the middle mouse button
/// aimed and left Ctrl sank the free camera.
const KEYBINDS_VERSION: u32 = 2;

/// Current bindings: a primary and secondary slot per action, and one input
/// each on a controller and a wheel.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    slots: [[Option<Binding>; 2]; InputAction::ALL.len()],
    /// What a controller and a steering wheel do.
    pub pads: PadBinds,
}

impl Default for Keybinds {
    fn default() -> Self {
        Self {
            slots: InputAction::ALL.map(InputAction::defaults),
            pads: PadBinds::default(),
        }
    }
}

impl Keybinds {
    pub fn bindings(&self, action: InputAction) -> [Option<Binding>; 2] {
        self.slots[action.index()]
    }

    /// The action of `context` and the slot `binding` is assigned to, if any.
    pub fn owner(&self, binding: Binding, context: ActionContext) -> Option<(InputAction, usize)> {
        InputAction::ALL
            .into_iter()
            .filter(|action| action.context() == context)
            .find_map(|action| {
                self.bindings(action)
                    .iter()
                    .position(|slot| *slot == Some(binding))
                    .map(|slot| (action, slot))
            })
    }

    /// Assigns `binding` to `action`'s `slot`. An input drives one action per
    /// context (`ActionContext`), so where it was bound in that context gets
    /// the input `slot` held before in exchange (or nothing, if the slot was
    /// empty). The swap is returned so the UI can say what moved. Unbindable
    /// inputs are ignored.
    pub fn assign(&mut self, action: InputAction, slot: usize, binding: Binding) -> Option<Swap> {
        if slot > 1 || !binding.is_bindable() {
            return None;
        }
        let previous = self
            .owner(binding, action.context())
            .filter(|owner| *owner != (action, slot));
        let replaced = self.slots[action.index()][slot];
        if let Some((other, other_slot)) = previous {
            self.slots[other.index()][other_slot] = replaced;
        }
        self.slots[action.index()][slot] = Some(binding);
        previous.map(|(other, other_slot)| Swap {
            action: other,
            slot: other_slot,
            replacement: replaced,
        })
    }

    /// Essential actions (`InputAction::is_essential`) with no binding.
    pub fn unbound_essentials(&self) -> Vec<InputAction> {
        InputAction::ALL
            .into_iter()
            .filter(|action| action.is_essential())
            .filter(|action| self.bindings(*action).iter().all(Option::is_none))
            .collect()
    }

    pub fn clear(&mut self, action: InputAction, slot: usize) {
        if slot <= 1 {
            self.slots[action.index()][slot] = None;
        }
    }

    /// Text form saved to `keybinds.txt`: one `action=binding,binding` line
    /// per action, with an empty value for an unbound slot.
    fn to_text(&self) -> String {
        let mut text = format!("version={KEYBINDS_VERSION}\n");
        for action in InputAction::ALL {
            let values: Vec<String> = self
                .bindings(action)
                .iter()
                .map(|slot| slot.and_then(Binding::save_value).unwrap_or_default())
                .collect();
            text.push_str(&format!("{}={}\n", action.save_key(), values.join(",")));
        }
        text + &self.pads.to_text()
    }

    /// Gives bindings from before version 2 the new keys for aiming and the
    /// free camera, where they still were the old defaults.
    fn move_aim(&mut self) {
        use Binding::{Key, Mouse};
        let ctrl = Some(Key(KeyCode::ControlLeft));
        for (action, old, new) in [
            (InputAction::FreecamDown, ctrl, Some(Key(KeyCode::KeyZ))),
            (InputAction::Aim, Some(Mouse(MouseButton::Middle)), ctrl),
        ] {
            let taken = (InputAction::ALL.into_iter()).any(|other| {
                other.context() == action.context() && self.bindings(other).contains(&new)
            });
            for slot in &mut self.slots[action.index()] {
                if *slot == old && !taken {
                    *slot = new;
                }
            }
        }
    }

    /// Reads saved bindings. Actions missing from the file keep their
    /// defaults, so new actions appear bound after an update, except for
    /// default inputs the file already gives another action in the same
    /// context, which stay with that action.
    fn from_text(text: &str) -> Self {
        let mut keybinds = Self::default();
        let mut loaded = [false; InputAction::ALL.len()];
        let mut version = 1;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if key.trim() == "version" {
                version = value.trim().parse().unwrap_or(1);
            }
            keybinds.pads.read(key.trim(), value);
            let Some(action) = InputAction::ALL
                .into_iter()
                .find(|action| action.save_key() == key.trim())
            else {
                continue;
            };
            let mut slots = [None, None];
            for (slot, part) in value.split(',').take(2).enumerate() {
                slots[slot] = Binding::parse(part.trim());
            }
            keybinds.slots[action.index()] = slots;
            loaded[action.index()] = true;
        }
        if version < 2 {
            keybinds.move_aim();
        }
        for action in InputAction::ALL {
            if loaded[action.index()] {
                continue;
            }
            for slot in 0..2 {
                let Some(binding) = keybinds.slots[action.index()][slot] else {
                    continue;
                };
                let taken = InputAction::ALL.into_iter().any(|other| {
                    loaded[other.index()]
                        && other.context() == action.context()
                        && keybinds.bindings(other).contains(&Some(binding))
                });
                if taken {
                    keybinds.slots[action.index()][slot] = None;
                }
            }
        }
        keybinds
    }
}

/// Which part of a press is asked for.
#[derive(Clone, Copy)]
enum Phase {
    Held,
    Began,
    Ended,
}

/// Reads input by action. Use this instead of `ButtonInput` for anything the
/// player can rebind. Key bindings read as released while a text field has
/// focus, and driving actions while the camera flies free.
#[derive(SystemParam)]
pub struct ActionInput<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    pads: Res<'w, Pads>,
    active: Res<'w, ActivePad>,
    keybinds: Res<'w, Keybinds>,
    focus: Option<Res<'w, InputFocus>>,
    text_fields: Query<'w, 's, (), With<EditableText>>,
    freecam: Res<'w, Freecam>,
    manning: Res<'w, Manning>,
    asked: Res<'w, Asked>,
}

impl ActionInput<'_, '_> {
    /// A text field has keyboard focus, so keys are being typed.
    pub fn typing(&self) -> bool {
        self.focus
            .as_ref()
            .and_then(|focus| focus.get())
            .is_some_and(|entity| self.text_fields.contains(entity))
    }

    pub fn pressed(&self, action: InputAction) -> bool {
        self.works(action) && self.bound(action, Phase::Held)
    }

    pub fn just_pressed(&self, action: InputAction) -> bool {
        self.works(action) && self.bound(action, Phase::Began)
    }

    pub fn just_released(&self, action: InputAction) -> bool {
        self.works(action) && self.bound(action, Phase::Ended)
    }

    /// How far `action` is pressed, from 0 to 1. A key is pressed fully.
    pub(crate) fn amount(&self, action: InputAction) -> f32 {
        if self.pressed_key(action) {
            1.0
        } else {
            self.pad_amount(action)
        }
    }

    /// How far `action` is pressed on a controller or wheel.
    pub(crate) fn pad_amount(&self, action: InputAction) -> f32 {
        if self.works(action) {
            self.pads.value(action)
        } else {
            0.0
        }
    }

    /// Whether a key or mouse button holds `action`.
    pub(crate) fn pressed_key(&self, action: InputAction) -> bool {
        self.works(action) && self.key_bound(action, Phase::Held)
    }

    /// Whether the player drives with a steering wheel.
    pub(crate) fn at_wheel(&self) -> bool {
        self.active.0 == Some(PadKind::Wheel)
    }

    /// How far the right stick turned the view in `dt` seconds, in the units
    /// of mouse motion.
    pub(crate) fn look(&self, dt: f32) -> Vec2 {
        self.pads.look() * LOOK_RATE / LOOK_SENSITIVITY * dt
    }

    /// How far `action` is pressed to fly the free camera with.
    pub(crate) fn flying(&self, action: InputAction) -> f32 {
        if !self.freecam.flying() {
            0.0
        } else if self.key_bound(action, Phase::Held) {
            1.0
        } else {
            self.pads.value(action)
        }
    }

    /// Whether `action` is held at the manned harpoon gun.
    pub(crate) fn manned(&self, action: InputAction) -> bool {
        self.manning.0.is_some() && self.bound(action, Phase::Held)
    }

    /// Whether `action` was just pressed at the manned harpoon gun.
    pub(crate) fn manned_now(&self, action: InputAction) -> bool {
        self.manning.0.is_some() && self.bound(action, Phase::Began)
    }

    fn works(&self, action: InputAction) -> bool {
        (action.works_in_freecam() || !self.freecam.flying())
            && (action.works_at_gun() || self.manning.0.is_none())
            && (self.asked.0 || !action.answers())
    }

    fn bound(&self, action: InputAction, phase: Phase) -> bool {
        let (held, before) = (self.pads.held(action), self.pads.was_held(action));
        let on_pad = match phase {
            Phase::Held => held,
            Phase::Began => held && !before,
            Phase::Ended => before && !held,
        };
        // A controller has no buttons to spare, so while a question stands its
        // answers borrow two.
        let borrowed = self.asked.0
            && !action.answers()
            && (self.pads.held(InputAction::Accept) || self.pads.held(InputAction::Decline));
        (on_pad && !borrowed) || self.key_bound(action, phase)
    }

    fn key_bound(&self, action: InputAction, phase: Phase) -> bool {
        fn test<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
            input: &ButtonInput<T>,
            button: T,
            phase: Phase,
        ) -> bool {
            match phase {
                Phase::Held => input.pressed(button),
                Phase::Began => input.just_pressed(button),
                Phase::Ended => input.just_released(button),
            }
        }
        let typing = self.typing();
        let bindings = self.keybinds.bindings(action);
        bindings.into_iter().flatten().any(|binding| match binding {
            Binding::Key(key) => !typing && test(&self.keys, key, phase),
            Binding::Mouse(button) => test(&self.mouse, button, phase),
        })
    }
}

/// Loads saved bindings at startup; a missing or unreadable file keeps the
/// defaults.
pub fn load_keybinds(mut keybinds: ResMut<Keybinds>, storage: Res<Storage>) {
    match storage.read(DataFile::Keybinds) {
        Ok(Some(text)) => *keybinds = Keybinds::from_text(&text),
        Ok(None) => {}
        Err(error) => warn!(
            "Could not read {}: {error}",
            storage.path(DataFile::Keybinds).display()
        ),
    }
}

/// Saves bindings whenever they change after startup.
pub fn save_keybinds(keybinds: Res<Keybinds>, storage: Res<Storage>) {
    if !keybinds.is_changed() || keybinds.is_added() {
        return;
    }
    if let Err(error) = storage.write(DataFile::Keybinds, &keybinds.to_text()) {
        warn!(
            "Could not save {}: {error}",
            storage.path(DataFile::Keybinds).display()
        );
    }
}
