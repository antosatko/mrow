//! Game controllers and steering wheels: what each input on them does, and
//! how far each action is pressed on them this frame.
//!
//! A pad and a wheel each have one input per `InputAction`, kept in
//! `Keybinds` beside the keys. Wheels bind only what can be reached with both
//! hands on the rim; looking around, the free camera and typing stay with
//! the other devices. The Start button is fixed: it opens the game menu.

use bevy::{
    input::{
        InputSystems,
        gamepad::{Gamepad, GamepadAxis, GamepadButton, GamepadSettings},
    },
    platform::collections::HashMap,
    prelude::*,
};

use super::{InputAction, Keybinds};

const ACTIONS: usize = InputAction::ALL.len();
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadKind {
    #[default]
    Pad,
    Wheel,
}

impl PadKind {
    pub const ALL: [Self; 2] = [Self::Pad, Self::Wheel];

    /// The start of its lines in `keybinds.txt`.
    const fn save_key(self) -> &'static str {
        match self {
            Self::Pad => "pad",
            Self::Wheel => "wheel",
        }
    }

    fn of(gamepad: &Gamepad, name: &str) -> Self {
        let name = name.to_lowercase();
        let named = ["wheel", "racing", "driving force", "g25", "g27", "g29"];
        let named = named.iter().any(|part| name.contains(part));
        let logitech = [
            0xc24f, 0xc260, 0xc261, 0xc262, 0xc266, 0xc267, 0xc26d, 0xc26e, 0xc294, 0xc295, 0xc298,
            0xc299, 0xc29a, 0xc29b, 0xca03,
        ];
        let thrustmaster = [
            0xb65d, 0xb65e, 0xb664, 0xb669, 0xb66d, 0xb66e, 0xb66f, 0xb677, 0xb67f, 0xb689, 0xb692,
            0xb696,
        ];
        let known = match (gamepad.vendor_id(), gamepad.product_id()) {
            (Some(LOGITECH), Some(product)) => logitech.contains(&product),
            (Some(THRUSTMASTER), Some(product)) => thrustmaster.contains(&product),
            // Fanatec and Moza make nothing else.
            (Some(0x0eb7 | 0x346e), _) => true,
            _ => false,
        };
        if named || known {
            Self::Wheel
        } else {
            Self::Pad
        }
    }
}

const LOGITECH: u16 = 0x046d;
const THRUSTMASTER: u16 = 0x044f;

/// One input of a pad or wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadInput {
    Button(GamepadButton),
    /// One way along an axis that rests in the middle.
    Stick(GamepadAxis, bool),
    /// An axis that rests at one end, whichever: it is learnt from the first
    /// thing the device says, as pedals often count backwards.
    Pedal(GamepadAxis),
    /// The wheel's own accelerator or brake, wherever its maker put it.
    Accelerator,
    BrakePedal,
}

/// The pedal axes (accelerator, brake) of a wheel, as Linux reports them.
fn pedals(gamepad: &Gamepad) -> (GamepadAxis, GamepadAxis) {
    use GamepadAxis::{LeftStickY, LeftZ, RightZ};
    match (gamepad.vendor_id(), gamepad.product_id()) {
        // The Logitech wheels for Xbox.
        (Some(LOGITECH), Some(0xc261 | 0xc262 | 0xc26d | 0xc26e)) => (LeftStickY, LeftZ),
        (Some(THRUSTMASTER), _) => (RightZ, LeftStickY),
        _ => (LeftZ, RightZ),
    }
}

/// The `n`th button of a wheel. Linux only numbers them.
const fn wheel_button(n: u32) -> GamepadButton {
    if cfg!(target_os = "linux") {
        // Key events (1), from the first joystick button on.
        return GamepadButton::Other((1 << 16) | (0x120 + n));
    }
    match n {
        0 => GamepadButton::South,
        1 => GamepadButton::East,
        2 => GamepadButton::West,
        3 => GamepadButton::North,
        4 => GamepadButton::RightTrigger,
        5 => GamepadButton::LeftTrigger,
        6 => GamepadButton::Select,
        _ => GamepadButton::Start,
    }
}
/// The number of the button that opens the game menu on a wheel.
const WHEEL_START: u32 = 9;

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
                // Joystick buttons are counted from one, as their labels are.
                let code = code & 0xffff;
                let number = code.checked_sub(0x120).unwrap_or(code) + 1;
                ("button".into(), number)
            }
            Self::Button(button) => {
                let found = BUTTONS.iter().find(|(known, _)| *known == button);
                (found.map_or("button", |(_, id)| id).into(), 0)
            }
            Self::Stick(GamepadAxis::Other(code), _) | Self::Pedal(GamepadAxis::Other(code)) => {
                ("axis".into(), code & 0xffff)
            }
            Self::Stick(axis, up) => {
                let way = if up { "up" } else { "down" };
                (format!("{}-{way}", axis_id(axis)), 0)
            }
            Self::Pedal(axis) => (format!("pedal-{}", axis_id(axis)), 0),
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
            Self::Pedal(axis) => format!("pedal:{}", axis_id(axis)),
            Self::Accelerator => "pedal:accelerator".into(),
            Self::BrakePedal => "pedal:brake".into(),
        }
    }

    fn parse(value: &str) -> Option<Self> {
        let (kind, id) = value.split_once(':')?;
        match (kind, id) {
            ("pedal", "accelerator") => Some(Self::Accelerator),
            ("pedal", "brake") => Some(Self::BrakePedal),
            ("pedal", _) => parse_axis(id).map(Self::Pedal),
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

    /// Binds `input` to `action`. The action that had it gets what `action`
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
            .find(|other| *other != action && binds[other.index()] == Some(input));
        if let Some(previous) = previous {
            binds[previous.index()] = replaced;
        }
        binds[action.index()] = Some(input);
        previous.map(|previous| (previous, replaced))
    }

    /// Its lines in `keybinds.txt`, such as `pad-handbrake=button:south`.
    pub(super) fn to_text(&self) -> String {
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
    pub(super) fn read(&mut self, key: &str, value: &str) {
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
    /// The end each pedal rests at.
    rests: HashMap<(Entity, GamepadAxis), f32>,
    axes: Vec<(Entity, PadKind, GamepadAxis, f32)>,
    pressed: Vec<(PadKind, GamepadButton)>,
    /// Frames for which key presses may be this controller's own.
    typing: u8,
}

/// Where the axes stood when a capture began.
#[derive(Clone, Debug, Default)]
pub struct PadCapture(HashMap<(Entity, GamepadAxis), f32>);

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
        for &(entity, kind, axis, value) in &self.axes {
            let steers = kind == PadKind::Pad || axis == GamepadAxis::LeftStickX;
            // A pedal says nothing until it is first touched.
            if !steers && value == 0.0 {
                continue;
            }
            let from = *capture.0.entry((entity, axis)).or_insert(value);
            if (value - from).abs() > PRESSED {
                let input = if steers {
                    PadInput::Stick(axis, value > from)
                } else {
                    PadInput::Pedal(axis)
                };
                return Some((kind, input));
            }
        }
        None
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Pads>()
        .init_resource::<ActivePad>()
        .init_resource::<super::Asked>()
        .add_systems(PreUpdate, (tune, sample).chain().after(InputSystems));
}

/// Wheels and pedals are exact: they need no dead zone of Bevy's.
fn tune(mut added: Query<(&Gamepad, &Name, &mut GamepadSettings), Added<Gamepad>>) {
    for (gamepad, name, mut settings) in &mut added {
        let kind = PadKind::of(gamepad, name);
        info!("{name} is used as a {}", kind.save_key());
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

fn sample(
    gamepads: Query<(Entity, &Gamepad, &Name)>,
    keybinds: Res<Keybinds>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pads: ResMut<Pads>,
    mut active: ResMut<ActivePad>,
) {
    let pads = &mut *pads;
    pads.before = pads.held;
    pads.values = [0.0; ACTIONS];
    pads.look = Vec2::ZERO;
    pads.menu = PadMenu::default();
    pads.axes.clear();
    pads.pressed.clear();
    pads.rests
        .retain(|(entity, _), _| gamepads.contains(*entity));

    let mut used = None;
    for (entity, gamepad, name) in &gamepads {
        let kind = PadKind::of(gamepad, name);
        let axis = |axis| gamepad.get_unclamped(axis).unwrap_or(0.0);
        for input in gamepad.get_analog_axes() {
            if let bevy::input::gamepad::GamepadInput::Axis(found) = input {
                pads.axes.push((entity, kind, *found, axis(*found)));
            }
        }
        let first = pads.pressed.len();
        let pressed = gamepad.get_just_pressed();
        pads.pressed.extend(pressed.map(|button| (kind, *button)));
        let mut busy = pads.pressed.len() > first;

        let (accelerator, brake) = pedals(gamepad);
        let rests = &mut pads.rests;
        let mut pedal = |axis: GamepadAxis| {
            let value = gamepad.get_unclamped(axis).unwrap_or(0.0);
            // It rests where it first says it is; until then it is up.
            if value == 0.0 && !rests.contains_key(&(entity, axis)) {
                return 0.0;
            }
            let rest = *rests.entry((entity, axis)).or_insert(value.signum());
            let down = (value - rest).abs() / 2.0;
            ((down - PEDAL.0) / (PEDAL.1 - PEDAL.0)).clamp(0.0, 1.0)
        };
        for action in InputAction::ALL {
            let value = match keybinds.pads.get(kind, action) {
                None => 0.0,
                Some(PadInput::Button(button)) => {
                    let down = f32::from(u8::from(gamepad.pressed(button)));
                    gamepad.get(button).unwrap_or(0.0).max(down)
                }
                Some(PadInput::Stick(found, up)) => {
                    let value = if up { axis(found) } else { -axis(found) };
                    match kind {
                        PadKind::Pad => past(value, DEAD_ZONE),
                        PadKind::Wheel => value.clamp(0.0, 1.0),
                    }
                }
                Some(PadInput::Pedal(axis)) => pedal(axis),
                Some(PadInput::Accelerator) => pedal(accelerator),
                Some(PadInput::BrakePedal) => pedal(brake),
            };
            let index = action.index();
            busy |= (value - pads.seen[index]).abs() > ACTIVE && value > 0.0;
            pads.values[index] = pads.values[index].max(value);
        }

        let down = |button| gamepad.just_pressed(button);
        let numbered = |n| kind == PadKind::Wheel && down(wheel_button(n));
        // Xbox wheels number B second, the others circle third.
        let xbox = pedals(gamepad).0 == GamepadAxis::LeftStickY;
        let menu = &mut pads.menu;
        menu.start |= down(GamepadButton::Start) || numbered(WHEEL_START);
        menu.confirm |= down(GamepadButton::South) || numbered(0);
        menu.back |= down(GamepadButton::East) || numbered(if xbox { 1 } else { 2 });
        let held = |button| i32::from(gamepad.pressed(button));
        let mut way = IVec2::new(
            held(GamepadButton::DPadRight) - held(GamepadButton::DPadLeft),
            held(GamepadButton::DPadDown) - held(GamepadButton::DPadUp),
        );
        if kind == PadKind::Pad {
            let stick = Vec2::new(
                axis(GamepadAxis::LeftStickX),
                -axis(GamepadAxis::LeftStickY),
            );
            if way == IVec2::ZERO && stick.length() > MENU_STICK {
                way = if stick.x.abs() > stick.y.abs() {
                    IVec2::new(stick.x.signum() as i32, 0)
                } else {
                    IVec2::new(0, stick.y.signum() as i32)
                };
            }
            let look = Vec2::new(
                axis(GamepadAxis::RightStickX),
                -axis(GamepadAxis::RightStickY),
            );
            let pushed = past(look.length(), DEAD_ZONE).powf(LOOK_CURVE);
            pads.look += look.normalize_or_zero() * pushed;
            busy |= pushed > ACTIVE;
        }
        if way != IVec2::ZERO {
            menu.way = way;
        }
        if busy {
            used = Some(kind);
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
