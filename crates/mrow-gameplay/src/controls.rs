//! Rebindable controls. Gameplay and UI read input through `ActionInput`
//! instead of naming keys, so the keybinds menu can change them.
//!
//! Each `InputAction` has a primary and a secondary binding, either a key or
//! a mouse button. Escape stays fixed and is not listed here: it opens the
//! game menu, closes windows, and cancels a rebind. The left mouse button
//! is bindable and still clicks the interface. Bindings are saved to
//! `keybinds.txt` whenever they change and loaded at startup.
//!
//! While a text field has keyboard focus, key bindings are ignored so typing
//! does not trigger actions; mouse bindings still work.

use bevy::{ecs::system::SystemParam, input_focus::InputFocus, prelude::*, text::EditableText};
use mrow_core::storage::{DataFile, Storage};

use crate::{camera::Freecam, reefs::Manning};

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
    /// Works the front or side utility.
    UseFront,
    /// Works the back utility.
    UseBack,
    /// Trades or repairs at the place the car is in.
    Interact,
    /// Guides the way to the next kind of place, then off.
    Navigate,
    /// Opens and closes the gun-building window.
    GunBuilding,
    /// Opens and closes the developer console.
    Console,
    /// Closes the topmost window.
    Back,
    Pause,
    SaveAndQuit,
}

/// Where an action is used. An input drives at most one action in each
/// context, so an interface modifier can share a key with a world action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionContext {
    World,
    Interface,
}

impl InputAction {
    /// Every action, in the order the keybinds menu lists them.
    pub const ALL: [Self; 20] = [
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
        Self::UseFront,
        Self::UseBack,
        Self::Interact,
        Self::Navigate,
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
            Self::UseFront => "use-front",
            Self::UseBack => "use-back",
            Self::Interact => "interact",
            Self::Navigate => "navigate",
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
            Self::Freecam | Self::Console | Self::Back | Self::Pause | Self::SaveAndQuit
        )
    }

    /// Whether it works for the car while a harpoon gun is manned.
    const fn works_at_gun(self) -> bool {
        matches!(
            self,
            Self::Interact | Self::Console | Self::Back | Self::Pause | Self::SaveAndQuit
        )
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
            Self::FreecamDown => [Some(Key(KeyCode::ControlLeft)), None],
            Self::Aim => [Some(Mouse(MouseButton::Middle)), Some(Key(KeyCode::KeyV))],
            Self::FireMain => [Some(Mouse(MouseButton::Left)), Some(Key(KeyCode::KeyF))],
            Self::UseFront => [Some(Key(KeyCode::ShiftLeft)), Some(Key(KeyCode::KeyQ))],
            Self::UseBack => [Some(Mouse(MouseButton::Right)), Some(Key(KeyCode::KeyG))],
            Self::Interact => [Some(Key(KeyCode::KeyE)), None],
            Self::Navigate => [Some(Key(KeyCode::KeyN)), None],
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

/// Bindable keys: key, save-file name, and display label.
const KEY_NAMES: &[(KeyCode, &str, &str)] = &[
    (KeyCode::KeyA, "a", "A"),
    (KeyCode::KeyB, "b", "B"),
    (KeyCode::KeyC, "c", "C"),
    (KeyCode::KeyD, "d", "D"),
    (KeyCode::KeyE, "e", "E"),
    (KeyCode::KeyF, "f", "F"),
    (KeyCode::KeyG, "g", "G"),
    (KeyCode::KeyH, "h", "H"),
    (KeyCode::KeyI, "i", "I"),
    (KeyCode::KeyJ, "j", "J"),
    (KeyCode::KeyK, "k", "K"),
    (KeyCode::KeyL, "l", "L"),
    (KeyCode::KeyM, "m", "M"),
    (KeyCode::KeyN, "n", "N"),
    (KeyCode::KeyO, "o", "O"),
    (KeyCode::KeyP, "p", "P"),
    (KeyCode::KeyQ, "q", "Q"),
    (KeyCode::KeyR, "r", "R"),
    (KeyCode::KeyS, "s", "S"),
    (KeyCode::KeyT, "t", "T"),
    (KeyCode::KeyU, "u", "U"),
    (KeyCode::KeyV, "v", "V"),
    (KeyCode::KeyW, "w", "W"),
    (KeyCode::KeyX, "x", "X"),
    (KeyCode::KeyY, "y", "Y"),
    (KeyCode::KeyZ, "z", "Z"),
    (KeyCode::Digit0, "0", "0"),
    (KeyCode::Digit1, "1", "1"),
    (KeyCode::Digit2, "2", "2"),
    (KeyCode::Digit3, "3", "3"),
    (KeyCode::Digit4, "4", "4"),
    (KeyCode::Digit5, "5", "5"),
    (KeyCode::Digit6, "6", "6"),
    (KeyCode::Digit7, "7", "7"),
    (KeyCode::Digit8, "8", "8"),
    (KeyCode::Digit9, "9", "9"),
    (KeyCode::F1, "f1", "F1"),
    (KeyCode::F2, "f2", "F2"),
    (KeyCode::F3, "f3", "F3"),
    (KeyCode::F4, "f4", "F4"),
    (KeyCode::F5, "f5", "F5"),
    (KeyCode::F6, "f6", "F6"),
    (KeyCode::F7, "f7", "F7"),
    (KeyCode::F8, "f8", "F8"),
    (KeyCode::F9, "f9", "F9"),
    (KeyCode::F10, "f10", "F10"),
    (KeyCode::F11, "f11", "F11"),
    (KeyCode::F12, "f12", "F12"),
    (KeyCode::ArrowUp, "up", "Up"),
    (KeyCode::ArrowDown, "down", "Down"),
    (KeyCode::ArrowLeft, "left", "Left"),
    (KeyCode::ArrowRight, "right", "Right"),
    (KeyCode::Space, "space", "Space"),
    (KeyCode::Enter, "enter", "Enter"),
    (KeyCode::Tab, "tab", "Tab"),
    (KeyCode::Backspace, "backspace", "Backspace"),
    (KeyCode::Delete, "delete", "Delete"),
    (KeyCode::Insert, "insert", "Insert"),
    (KeyCode::Home, "home", "Home"),
    (KeyCode::End, "end", "End"),
    (KeyCode::PageUp, "page-up", "Page Up"),
    (KeyCode::PageDown, "page-down", "Page Down"),
    (KeyCode::ShiftLeft, "shift-left", "Left Shift"),
    (KeyCode::ShiftRight, "shift-right", "Right Shift"),
    (KeyCode::ControlLeft, "control-left", "Left Ctrl"),
    (KeyCode::ControlRight, "control-right", "Right Ctrl"),
    (KeyCode::AltLeft, "alt-left", "Left Alt"),
    (KeyCode::AltRight, "alt-right", "Right Alt"),
    (KeyCode::CapsLock, "caps-lock", "Caps Lock"),
    (KeyCode::Backquote, "backquote", "`"),
    (KeyCode::Minus, "minus", "-"),
    (KeyCode::Equal, "equal", "="),
    (KeyCode::BracketLeft, "bracket-left", "["),
    (KeyCode::BracketRight, "bracket-right", "]"),
    (KeyCode::Backslash, "backslash", "\\"),
    (KeyCode::Semicolon, "semicolon", ";"),
    (KeyCode::Quote, "quote", "'"),
    (KeyCode::Comma, "comma", ","),
    (KeyCode::Period, "period", "."),
    (KeyCode::Slash, "slash", "/"),
    (KeyCode::Numpad0, "numpad-0", "Numpad 0"),
    (KeyCode::Numpad1, "numpad-1", "Numpad 1"),
    (KeyCode::Numpad2, "numpad-2", "Numpad 2"),
    (KeyCode::Numpad3, "numpad-3", "Numpad 3"),
    (KeyCode::Numpad4, "numpad-4", "Numpad 4"),
    (KeyCode::Numpad5, "numpad-5", "Numpad 5"),
    (KeyCode::Numpad6, "numpad-6", "Numpad 6"),
    (KeyCode::Numpad7, "numpad-7", "Numpad 7"),
    (KeyCode::Numpad8, "numpad-8", "Numpad 8"),
    (KeyCode::Numpad9, "numpad-9", "Numpad 9"),
];

const MOUSE_NAMES: &[(MouseButton, &str, &str)] = &[
    (MouseButton::Left, "left", "Left mouse"),
    (MouseButton::Right, "right", "Right mouse"),
    (MouseButton::Middle, "middle", "Middle mouse"),
    (MouseButton::Back, "back", "Mouse back"),
    (MouseButton::Forward, "forward", "Mouse forward"),
];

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

/// Version written to `keybinds.txt`.
const KEYBINDS_VERSION: u32 = 1;

/// Current bindings: a primary and secondary slot per action.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    slots: [[Option<Binding>; 2]; InputAction::ALL.len()],
}

impl Default for Keybinds {
    fn default() -> Self {
        Self {
            slots: InputAction::ALL.map(InputAction::defaults),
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
        text
    }

    /// Reads saved bindings. Actions missing from the file keep their
    /// defaults, so new actions appear bound after an update, except for
    /// default inputs the file already gives another action in the same
    /// context, which stay with that action.
    fn from_text(text: &str) -> Self {
        let mut keybinds = Self::default();
        let mut loaded = [false; InputAction::ALL.len()];
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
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

/// Reads input by action. Use this instead of `ButtonInput` for anything the
/// player can rebind. Key bindings read as released while a text field has
/// focus, and driving actions while the camera flies free.
#[derive(SystemParam)]
pub struct ActionInput<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    keybinds: Res<'w, Keybinds>,
    focus: Option<Res<'w, InputFocus>>,
    text_fields: Query<'w, 's, (), With<EditableText>>,
    freecam: Res<'w, Freecam>,
    manning: Res<'w, Manning>,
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
        self.any(action, |keys, mouse, binding| match binding {
            Binding::Key(key) => keys.pressed(key),
            Binding::Mouse(button) => mouse.pressed(button),
        })
    }

    pub fn just_pressed(&self, action: InputAction) -> bool {
        self.any(action, |keys, mouse, binding| match binding {
            Binding::Key(key) => keys.just_pressed(key),
            Binding::Mouse(button) => mouse.just_pressed(button),
        })
    }

    pub fn just_released(&self, action: InputAction) -> bool {
        self.any(action, |keys, mouse, binding| match binding {
            Binding::Key(key) => keys.just_released(key),
            Binding::Mouse(button) => mouse.just_released(button),
        })
    }

    /// Whether `action` is held to fly the free camera with.
    pub(crate) fn flying(&self, action: InputAction) -> bool {
        self.freecam.flying()
            && self.bound(action, |keys, mouse, binding| match binding {
                Binding::Key(key) => keys.pressed(key),
                Binding::Mouse(button) => mouse.pressed(button),
            })
    }

    fn any(
        &self,
        action: InputAction,
        test: impl Fn(&ButtonInput<KeyCode>, &ButtonInput<MouseButton>, Binding) -> bool,
    ) -> bool {
        (action.works_in_freecam() || !self.freecam.flying())
            && (action.works_at_gun() || self.manning.0.is_none())
            && self.bound(action, test)
    }

    /// Whether `action` is held at the manned harpoon gun.
    pub(crate) fn manned(&self, action: InputAction) -> bool {
        self.manning.0.is_some()
            && self.bound(action, |keys, mouse, binding| match binding {
                Binding::Key(key) => keys.pressed(key),
                Binding::Mouse(button) => mouse.pressed(button),
            })
    }

    /// Whether `action` was just pressed at the manned harpoon gun.
    pub(crate) fn manned_now(&self, action: InputAction) -> bool {
        self.manning.0.is_some()
            && self.bound(action, |keys, mouse, binding| match binding {
                Binding::Key(key) => keys.just_pressed(key),
                Binding::Mouse(button) => mouse.just_pressed(button),
            })
    }

    fn bound(
        &self,
        action: InputAction,
        test: impl Fn(&ButtonInput<KeyCode>, &ButtonInput<MouseButton>, Binding) -> bool,
    ) -> bool {
        let typing = self.typing();
        self.keybinds
            .bindings(action)
            .into_iter()
            .flatten()
            .filter(|binding| !(typing && matches!(binding, Binding::Key(_))))
            .any(|binding| test(&self.keys, &self.mouse, binding))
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
