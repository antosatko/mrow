//! What each action is bound to on a controller and on a steering wheel
//! (`PadBinds`), the names those inputs have, and their lines in
//! `keybinds.txt`.

use bevy::{
    input::gamepad::{GamepadAxis, GamepadButton},
    prelude::*,
};

use super::PadKind;
use crate::controls::InputAction;

pub(super) const ACTIONS: usize = InputAction::ALL.len();

/// The `n`th button of a wheel. They have numbers and no names.
pub(super) const fn wheel_button(n: u32) -> GamepadButton {
    GamepadButton::Other(n)
}

/// The `n`th axis of a wheel. The first is always the rim.
pub(super) const fn wheel_axis(n: u32) -> GamepadAxis {
    match n {
        0 => GamepadAxis::LeftStickX,
        n => GamepadAxis::Other(n),
    }
}

/// One input of a pad or wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadInput {
    Button(GamepadButton),
    /// One way along an axis that rests in the middle.
    Stick(GamepadAxis, bool),
    /// An axis that rests at one end, and whether pressing it counts up:
    /// many pedals count backwards.
    Pedal(GamepadAxis, bool),
    /// The wheel's own accelerator or brake, wherever its maker put it
    /// (`wheel::Layout`).
    Accelerator,
    BrakePedal,
}

/// The buttons that have names, with their ids.
const BUTTONS: &[(GamepadButton, &str)] = &[
    (GamepadButton::South, "south"),
    (GamepadButton::East, "east"),
    (GamepadButton::West, "west"),
    (GamepadButton::North, "north"),
    (GamepadButton::C, "c"),
    (GamepadButton::Z, "z"),
    (GamepadButton::LeftTrigger, "left-bumper"),
    (GamepadButton::RightTrigger, "right-bumper"),
    (GamepadButton::LeftTrigger2, "left-trigger"),
    (GamepadButton::RightTrigger2, "right-trigger"),
    (GamepadButton::Select, "select"),
    (GamepadButton::Start, "start"),
    (GamepadButton::Mode, "mode"),
    (GamepadButton::LeftThumb, "left-stick"),
    (GamepadButton::RightThumb, "right-stick"),
    (GamepadButton::DPadUp, "dpad-up"),
    (GamepadButton::DPadDown, "dpad-down"),
    (GamepadButton::DPadLeft, "dpad-left"),
    (GamepadButton::DPadRight, "dpad-right"),
];

const AXES: &[(GamepadAxis, &str)] = &[
    (GamepadAxis::LeftStickX, "left-x"),
    (GamepadAxis::LeftStickY, "left-y"),
    (GamepadAxis::LeftZ, "left-z"),
    (GamepadAxis::RightStickX, "right-x"),
    (GamepadAxis::RightStickY, "right-y"),
    (GamepadAxis::RightZ, "right-z"),
];

fn axis_id(axis: GamepadAxis) -> String {
    let known = AXES.iter().find(|(known, _)| *known == axis);
    match (known, axis) {
        (Some((_, id)), _) => (*id).to_owned(),
        (None, GamepadAxis::Other(code)) => code.to_string(),
        (None, _) => String::new(),
    }
}

fn parse_axis(id: &str) -> Option<GamepadAxis> {
    let known = AXES.iter().find(|(_, known)| *known == id);
    known
        .map(|(axis, _)| *axis)
        .or_else(|| id.parse().ok().map(GamepadAxis::Other))
}

impl PadInput {
    /// The id its name has in the strings (`binding.pad.<id>`), and the
    /// number that goes with it for an input without a name of its own.
    pub fn id(self, kind: PadKind) -> (String, u32) {
        match self {
            Self::Stick(GamepadAxis::LeftStickX, right) if kind == PadKind::Wheel => {
                let way = if right { "right" } else { "left" };
                (format!("wheel-{way}"), 0)
            }
            Self::Button(GamepadButton::Other(code)) => {
                // Counted from one, as their labels are.
                ("button".into(), code + 1)
            }
            Self::Button(button) => {
                let found = BUTTONS.iter().find(|(known, _)| *known == button);
                (found.map_or("button", |(_, id)| id).into(), 0)
            }
            Self::Stick(GamepadAxis::Other(code), _) | Self::Pedal(GamepadAxis::Other(code), _) => {
                ("axis".into(), code + 1)
            }
            Self::Stick(axis, up) => {
                let way = if up { "up" } else { "down" };
                (format!("{}-{way}", axis_id(axis)), 0)
            }
            Self::Pedal(axis, _) => (format!("pedal-{}", axis_id(axis)), 0),
            Self::Accelerator => ("accelerator".into(), 0),
            Self::BrakePedal => ("brake-pedal".into(), 0),
        }
    }

    fn save_value(self) -> String {
        match self {
            Self::Button(GamepadButton::Other(code)) => format!("button:{code}"),
            Self::Button(_) => format!("button:{}", self.id(PadKind::Pad).0),
            Self::Stick(axis, true) => format!("up:{}", axis_id(axis)),
            Self::Stick(axis, false) => format!("down:{}", axis_id(axis)),
            Self::Pedal(axis, true) => format!("pedal-up:{}", axis_id(axis)),
            Self::Pedal(axis, false) => format!("pedal-down:{}", axis_id(axis)),
            Self::Accelerator => "pedal:accelerator".into(),
            Self::BrakePedal => "pedal:brake".into(),
        }
    }

    fn parse(value: &str) -> Option<Self> {
        let (kind, id) = value.split_once(':')?;
        match (kind, id) {
            ("pedal", "accelerator") => Some(Self::Accelerator),
            ("pedal", "brake") => Some(Self::BrakePedal),
            ("pedal-up", _) => parse_axis(id).map(|axis| Self::Pedal(axis, true)),
            ("pedal-down", _) => parse_axis(id).map(|axis| Self::Pedal(axis, false)),
            ("up", _) => parse_axis(id).map(|axis| Self::Stick(axis, true)),
            ("down", _) => parse_axis(id).map(|axis| Self::Stick(axis, false)),
            ("button", _) => {
                let known = BUTTONS.iter().find(|(_, known)| *known == id);
                known
                    .map(|(button, _)| *button)
                    .or_else(|| id.parse().ok().map(GamepadButton::Other))
                    .map(Self::Button)
            }
            _ => None,
        }
    }
}

/// What each action is bound to on a pad and on a wheel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadBinds([[Option<PadInput>; ACTIONS]; 2]);

impl Default for PadBinds {
    fn default() -> Self {
        Self(PadKind::ALL.map(|kind| InputAction::ALL.map(|action| default_for(kind, action))))
    }
}

fn default_for(kind: PadKind, action: InputAction) -> Option<PadInput> {
    use GamepadButton as B;
    use PadInput::{Accelerator, BrakePedal, Button, Stick};
    let input = match (kind, action) {
        (_, InputAction::SteerLeft) => Stick(GamepadAxis::LeftStickX, false),
        (_, InputAction::SteerRight) => Stick(GamepadAxis::LeftStickX, true),
        // The answers share these while a question stands (`Asked`).
        (_, InputAction::Navigate | InputAction::Accept) => Button(B::DPadUp),
        (_, InputAction::ResetCar | InputAction::Decline) => Button(B::DPadDown),
        (_, InputAction::Pause) => Button(B::DPadLeft),
        // The shoulder buttons, or the paddles behind the rim.
        (PadKind::Pad, InputAction::PreviousPage) => Button(B::LeftTrigger),
        (PadKind::Pad, InputAction::NextPage) => Button(B::RightTrigger),
        (PadKind::Wheel, InputAction::PreviousPage) => Button(wheel_button(5)),
        (PadKind::Wheel, InputAction::NextPage) => Button(wheel_button(4)),
        (PadKind::Pad, action) => Button(match action {
            InputAction::Accelerate => B::RightTrigger2,
            InputAction::Brake => B::LeftTrigger2,
            InputAction::Handbrake => B::South,
            InputAction::CameraView => B::RightThumb,
            InputAction::Freecam => B::DPadRight,
            InputAction::FreecamDown => B::LeftThumb,
            InputAction::Aim => B::LeftTrigger,
            InputAction::FireMain => B::RightTrigger,
            InputAction::UseFront => B::West,
            // Shared with the free camera, where utilities rest.
            InputAction::UseSide => B::LeftThumb,
            InputAction::UseBack => B::East,
            InputAction::Interact => B::North,
            InputAction::GunBuilding => B::Select,
            _ => return None,
        }),
        (PadKind::Wheel, InputAction::Accelerate) => Accelerator,
        (PadKind::Wheel, InputAction::Brake) => BrakePedal,
        (PadKind::Wheel, InputAction::CameraView) => Button(B::DPadRight),
        // The paddles behind the rim do what is needed in a bend.
        (PadKind::Wheel, action) => Button(wheel_button(match action {
            InputAction::UseFront => 0,
            InputAction::UseBack => 1,
            InputAction::SwitchGun => 2,
            InputAction::Interact => 3,
            InputAction::FireMain => 4,
            InputAction::Handbrake => 5,
            InputAction::GunBuilding => 6,
            InputAction::UseSide => 7,
            _ => return None,
        })),
    };
    Some(input)
}

impl PadBinds {
    pub fn get(&self, kind: PadKind, action: InputAction) -> Option<PadInput> {
        self.0[kind as usize][action.index()]
    }

    pub fn clear(&mut self, kind: PadKind, action: InputAction) {
        self.0[kind as usize][action.index()] = None;
    }

    /// Binds `input` to `action`. The action of the same context that had it gets what `action`
    /// had before, and is returned with that.
    pub fn assign(
        &mut self,
        kind: PadKind,
        action: InputAction,
        input: PadInput,
    ) -> Option<(InputAction, Option<PadInput>)> {
        let binds = &mut self.0[kind as usize];
        let replaced = binds[action.index()];
        let previous = (InputAction::ALL.into_iter())
            .filter(|other| *other != action && other.context() == action.context())
            .find(|other| binds[other.index()] == Some(input));
        if let Some(previous) = previous {
            binds[previous.index()] = replaced;
        }
        binds[action.index()] = Some(input);
        previous.map(|previous| (previous, replaced))
    }

    /// Its lines in `keybinds.txt`, such as `pad-handbrake=button:south`.
    pub(in crate::controls) fn to_text(&self) -> String {
        let mut text = String::new();
        for kind in PadKind::ALL {
            for action in InputAction::ALL {
                let value = self.get(kind, action).map(PadInput::save_value);
                text.push_str(&format!(
                    "{}-{}={}\n",
                    kind.save_key(),
                    action.save_key(),
                    value.unwrap_or_default()
                ));
            }
        }
        text
    }

    /// Reads one line of `keybinds.txt`, if it is one of these.
    pub(in crate::controls) fn read(&mut self, key: &str, value: &str) {
        for kind in PadKind::ALL {
            let action = key
                .strip_prefix(kind.save_key())
                .and_then(|rest| rest.strip_prefix('-'));
            let action = (InputAction::ALL.into_iter())
                .find(|known| action.is_some_and(|action| action == known.save_key()));
            if let Some(action) = action {
                self.0[kind as usize][action.index()] = PadInput::parse(value.trim());
            }
        }
    }
}
