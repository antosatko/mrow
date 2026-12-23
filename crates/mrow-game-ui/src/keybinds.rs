//! Keybinds menu state: which binding slot is waiting for input, the labels
//! shown on each slot, and the capture of the next key or mouse button.
//!
//! Activating a slot starts a capture and focuses that slot's button. The
//! next key press reaches the button as focused input, which the capture
//! observer takes before anything else sees it: Escape cancels, Delete clears
//! the slot, any other bindable key is assigned. Mouse buttons are captured
//! by `capture_mouse_binding`. The click that started the capture can never
//! end it. A left click on a button acts on that button instead of being
//! bound (another slot moves the capture, closing the menu cancels it); a
//! left click anywhere else binds the left button. Keyboard navigation is off
//! during a capture so the key goes
//! to the binding. The third slot takes an input of the controller or wheel
//! last used (`capture_pad_binding`); Delete and Escape work the same there.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::{FocusCause, FocusedInput, InputFocus},
    picking::{events::PointerPress, hover::HoverMap, pointer::PointerButton},
    prelude::*,
    ui_widgets::{Activate, Button},
};
use mrow_ui::{CarbonInline, CarbonNavigation, CarbonStrings};

use crate::{
    confirm::{ConfirmButton, confirm_activation},
    strings::{action_key, binding_label, pad_label},
};
use mrow_gameplay::controls::{
    ActivePad, Binding, InputAction, Keybinds, PadCapture, PadInput, PadKind, Pads,
};

/// The slot of the controller's input, after the two for keys.
pub(super) const PAD_SLOT: usize = 2;

/// Any input a slot can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Input {
    Key(Binding),
    Pad(PadKind, PadInput),
}

impl Input {
    fn label(self, strings: &CarbonStrings) -> String {
        match self {
            Self::Key(binding) => binding_label(strings, binding),
            Self::Pad(kind, input) => pad_label(strings, kind, input),
        }
    }
}

/// A binding slot waiting for input. The capture is `armed` only once every
/// key and mouse button has been released after it started, so the click or
/// Enter that started it (including its release) can never be captured,
/// whichever frames the press, release, and activation land in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Capture {
    pub(super) action: InputAction,
    pub(super) slot: usize,
    armed: bool,
}

#[derive(Resource, Debug, Default)]
pub(super) struct KeybindCapture(pub(super) Option<Capture>);

/// The pointer button of the last press on a slot button. Bevy's buttons
/// activate on any mouse button, but only a left click (or the keyboard)
/// starts a capture; otherwise binding a right click would restart it.
#[derive(Resource, Debug, Default)]
pub(super) struct SlotPressButton(Option<PointerButton>);

/// Remembers which pointer button pressed a slot button.
pub(super) fn record_slot_press(press: On<PointerPress>, mut last: ResMut<SlotPressButton>) {
    last.0 = Some(press.button);
}

/// Display-only labels for the keybinds menu.
#[derive(Resource, Debug, Default)]
pub(super) struct KeybindsViewModel {
    labels: Vec<[String; 3]>,
    /// The kind of controller whose inputs are shown: the last one used.
    pad: PadKind,
    status: String,
    /// Names the essential actions left without a key; empty when none are.
    warning: String,
}

impl KeybindsViewModel {
    fn update(
        &mut self,
        keybinds: &Keybinds,
        capture: Option<Capture>,
        status: &KeybindStatus,
        strings: &CarbonStrings,
    ) {
        self.labels = InputAction::ALL
            .iter()
            .map(|action| {
                let [first, second] = keybinds.bindings(*action).map(|key| key.map(Input::Key));
                let pad = keybinds.pads.get(self.pad, *action);
                let bindings = [first, second, pad.map(|input| Input::Pad(self.pad, input))];
                [0, 1, PAD_SLOT].map(|slot| {
                    if capture
                        .is_some_and(|capture| (capture.action, capture.slot) == (*action, slot))
                    {
                        strings.text("keybinds.capture")
                    } else {
                        bindings[slot]
                            .map_or_else(|| "-".to_owned(), |binding| binding.label(strings))
                    }
                })
            })
            .collect();
        self.status = match (capture, status.0) {
            (Some(capture), _) => strings.plain(
                if capture.slot == PAD_SLOT {
                    "keybinds.waiting_pad"
                } else {
                    "keybinds.waiting"
                },
                &[("action", action_name(strings, capture.action))],
            ),
            (None, Some(message)) => message.text(strings),
            (None, None) => strings.text("keybinds.idle"),
        };
        let unbound = keybinds.unbound_essentials();
        self.warning = if unbound.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = unbound
                .into_iter()
                .map(|action| strings.text(action_key(action)))
                .collect();
            strings.plain(
                "keybinds.unbound_warning",
                &[("actions", CarbonInline::text(names.join(", ")))],
            )
        };
    }

    fn label(&self, action: InputAction, slot: usize) -> &str {
        InputAction::ALL
            .iter()
            .position(|candidate| *candidate == action)
            .and_then(|index| self.labels.get(index))
            .map_or("", |labels| labels[slot.min(PAD_SLOT)].as_str())
    }
}

/// The outcome of the last change, such as which action lost a key. Kept as
/// data and worded when shown, so it follows the selected language.
#[derive(Resource, Debug, Default)]
pub(super) struct KeybindStatus(Option<StatusMessage>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StatusMessage {
    Cleared(InputAction),
    Restored,
    NotBindable(Input),
    /// `binding` was taken from `previous`, which got `replacement`, the
    /// input the slot held before, in exchange (or nothing).
    Moved {
        binding: Input,
        action: InputAction,
        previous: InputAction,
        replacement: Option<Input>,
    },
    Assigned {
        binding: Input,
        action: InputAction,
    },
}

impl StatusMessage {
    fn text(self, strings: &CarbonStrings) -> String {
        let input = |binding: Input| CarbonInline::text(binding.label(strings));
        match self {
            Self::Cleared(action) => strings.plain(
                "keybinds.cleared",
                &[("action", action_name(strings, action))],
            ),
            Self::Restored => strings.text("keybinds.restored"),
            Self::NotBindable(binding) => {
                strings.plain("keybinds.not_bindable", &[("input", input(binding))])
            }
            Self::Moved {
                binding,
                action,
                previous,
                replacement: None,
            } => strings.plain(
                "keybinds.moved",
                &[
                    ("input", input(binding)),
                    ("action", action_name(strings, action)),
                    ("previous", action_name(strings, previous)),
                ],
            ),
            Self::Moved {
                binding,
                action,
                previous,
                replacement: Some(replacement),
            } => strings.plain(
                "keybinds.swapped",
                &[
                    ("input", input(binding)),
                    ("action", action_name(strings, action)),
                    ("previous", action_name(strings, previous)),
                    ("replacement", input(replacement)),
                ],
            ),
            Self::Assigned { binding, action } => strings.plain(
                "keybinds.assigned",
                &[
                    ("input", input(binding)),
                    ("action", action_name(strings, action)),
                ],
            ),
        }
    }
}

fn action_name(strings: &CarbonStrings, action: InputAction) -> CarbonInline {
    CarbonInline::text(strings.text(action_key(action)))
}

/// A binding slot button; activating it starts a capture.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct KeybindSlot {
    pub(super) action: InputAction,
    pub(super) slot: usize,
}

impl Default for KeybindSlot {
    fn default() -> Self {
        Self {
            action: InputAction::Accelerate,
            slot: 0,
        }
    }
}

/// The text on a binding slot button.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct KeybindSlotLabel(pub(super) KeybindSlot);

#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct KeybindsStatusText;

/// The warning about essential actions without a key; hidden when there are
/// none.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct KeybindsWarningText;

/// Starts capturing for the activated slot and keeps focus on it.
pub(super) fn start_capture(
    activate: On<Activate>,
    slots: Query<&KeybindSlot>,
    mut capture: ResMut<KeybindCapture>,
    mut status: ResMut<KeybindStatus>,
    mut focus: ResMut<InputFocus>,
    mut navigation: ResMut<CarbonNavigation>,
    mut last_press: ResMut<SlotPressButton>,
) {
    if last_press
        .0
        .take()
        .is_some_and(|button| button != PointerButton::Primary)
    {
        return;
    }
    let Ok(slot) = slots.get(activate.entity) else {
        return;
    };
    capture.0 = Some(Capture {
        action: slot.action,
        slot: slot.slot,
        armed: false,
    });
    status.0 = None;
    focus.set(activate.entity, FocusCause::Navigated);
    navigation.enabled = false;
}

/// Takes the next key pressed while this slot's button is capturing.
pub(super) fn capture_key_binding(
    mut event: On<FocusedInput<KeyboardInput>>,
    slots: Query<&KeybindSlot>,
    mut capture: ResMut<KeybindCapture>,
    mut keybinds: ResMut<Keybinds>,
    mut status: ResMut<KeybindStatus>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut navigation: ResMut<CarbonNavigation>,
    mut last_press: ResMut<SlotPressButton>,
    view_model: Res<KeybindsViewModel>,
) {
    // A key press may activate the slot next; it is not a pointer press.
    last_press.0 = None;
    let Some(active) = capture.0.filter(|capture| capture.armed) else {
        return;
    };
    let Ok(slot) = slots.get(event.focused_entity) else {
        return;
    };
    if (slot.action, slot.slot) != (active.action, active.slot) {
        return;
    }
    // The capture owns this key: no tab or arrow navigation, and gameplay and
    // window input do not see it this frame.
    event.propagate(false);
    let input = event.input.clone();
    if input.state != ButtonState::Pressed || input.repeat {
        return;
    }
    keys.clear_just_pressed(input.key_code);

    status.0 = match input.key_code {
        KeyCode::Escape => None,
        KeyCode::Delete => {
            if active.slot == PAD_SLOT {
                keybinds.pads.clear(view_model.pad, active.action);
            } else {
                keybinds.clear(active.action, active.slot);
            }
            Some(StatusMessage::Cleared(active.action))
        }
        key if active.slot == PAD_SLOT => {
            Some(StatusMessage::NotBindable(Input::Key(Binding::Key(key))))
        }
        key => Some(assign(&mut keybinds, active, Binding::Key(key))),
    };
    capture.0 = None;
    navigation.enabled = true;
}

/// Arms the capture once all input is released, then captures a mouse button
/// for the active slot.
pub(super) fn capture_mouse_binding(
    mut capture: ResMut<KeybindCapture>,
    keys: Res<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keybinds: ResMut<Keybinds>,
    mut status: ResMut<KeybindStatus>,
    mut navigation: ResMut<CarbonNavigation>,
    hover: Res<HoverMap>,
    buttons: Query<(), With<Button>>,
    parents: Query<&ChildOf>,
    pads: Res<Pads>,
) {
    let Some(active) = capture.0 else {
        return;
    };
    if !active.armed {
        // Listen only once the input that started the capture is fully released.
        let all_released = mouse.get_pressed().next().is_none()
            && keys.get_pressed().next().is_none()
            && pads.quiet();
        if all_released && let Some(capture) = capture.0.as_mut() {
            capture.armed = true;
        }
        return;
    }
    // A left click on a button is meant for that button: clicking another
    // slot moves the capture there, Close cancels it, and clicking the
    // waiting slot starts it again.
    let on_button = || {
        hover.values().flat_map(|hits| hits.keys()).any(|hovered| {
            std::iter::once(*hovered)
                .chain(parents.iter_ancestors(*hovered))
                .any(|entity| buttons.contains(entity))
        })
    };
    let Some(button) = mouse
        .get_just_pressed()
        .copied()
        .find(|button| *button != MouseButton::Left || !on_button())
    else {
        return;
    };
    mouse.clear_just_pressed(button);
    status.0 =
        (active.slot != PAD_SLOT).then(|| assign(&mut keybinds, active, Binding::Mouse(button)));
    capture.0 = None;
    navigation.enabled = true;
}

/// Takes the next button pressed or axis moved on a controller for the third
/// slot. Its menu button cancels any capture, and its back button one for a
/// key.
pub(super) fn capture_pad_binding(
    mut pads: ResMut<Pads>,
    mut capture: ResMut<KeybindCapture>,
    mut keybinds: ResMut<Keybinds>,
    mut status: ResMut<KeybindStatus>,
    mut navigation: ResMut<CarbonNavigation>,
    mut since: Local<PadCapture>,
) {
    let Some(active) = capture.0.filter(|capture| capture.armed) else {
        if !since.is_empty() {
            *since = PadCapture::default();
        }
        return;
    };
    let captured = pads.captured(&mut since);
    // The buttons do nothing else during a capture.
    let menu = pads.take_menu();
    let for_pad = active.slot == PAD_SLOT;
    if menu.start || (menu.back && !for_pad) {
        status.0 = None;
    } else if let Some((kind, input)) = captured.filter(|_| for_pad) {
        let binding = Input::Pad(kind, input);
        let action = active.action;
        status.0 = Some(match keybinds.pads.assign(kind, action, input) {
            Some((previous, replacement)) => StatusMessage::Moved {
                binding,
                action,
                previous,
                replacement: replacement.map(|input| Input::Pad(kind, input)),
            },
            None => StatusMessage::Assigned { binding, action },
        });
    } else {
        return;
    }
    capture.0 = None;
    navigation.enabled = true;
}

/// Cancels a capture when the keybinds menu closes.
pub(super) fn cancel_capture(
    mut capture: ResMut<KeybindCapture>,
    mut navigation: ResMut<CarbonNavigation>,
) {
    if capture.0.take().is_some() {
        navigation.enabled = true;
    }
}

fn assign(keybinds: &mut Keybinds, active: Capture, binding: Binding) -> StatusMessage {
    let input = Input::Key(binding);
    if !binding.is_bindable() {
        return StatusMessage::NotBindable(input);
    }
    match keybinds.assign(active.action, active.slot, binding) {
        Some(swap) => StatusMessage::Moved {
            binding: input,
            action: active.action,
            previous: swap.action,
            replacement: swap.replacement.map(Input::Key),
        },
        None => StatusMessage::Assigned {
            binding: input,
            action: active.action,
        },
    }
}

/// Resets every binding to its default on a confirmed activation of the
/// reset button (`ConfirmButton`).
pub(super) fn reset_keybinds(
    activate: On<Activate>,
    mut confirms: Query<&mut ConfirmButton>,
    mut keybinds: ResMut<Keybinds>,
    mut status: ResMut<KeybindStatus>,
) {
    if !confirm_activation(&mut confirms, activate.entity) {
        return;
    }
    *keybinds = Keybinds::default();
    status.0 = Some(StatusMessage::Restored);
}

/// The name of `action`'s input, as prompts show it: on the controller in
/// use, or its first key, or a marker that it has none.
fn action_key_label(
    keybinds: &Keybinds,
    active: ActivePad,
    strings: &CarbonStrings,
    action: InputAction,
) -> String {
    let on_pad = active.0.and_then(|kind| {
        let input = keybinds.pads.get(kind, action)?;
        Some(pad_label(strings, kind, input))
    });
    if let Some(label) = on_pad {
        return label;
    }
    keybinds
        .bindings(action)
        .into_iter()
        .flatten()
        .next()
        .map_or_else(
            || strings.text("keybinds.unbound"),
            |binding| binding_label(strings, binding),
        )
}

/// Strings argument naming `action`'s key: `{key-<id>}`, such as
/// `{key-interact}`, usable in any string.
pub(super) fn key_argument(action: InputAction) -> String {
    format!("key-{}", action.save_key())
}

/// Keeps the `{key-<action>}` strings arguments on each action's current key,
/// so help text and glossary entries name the keys the player bound. Writes
/// only what changed: every text projection re-runs when strings change.
pub(super) fn sync_key_arguments(
    keybinds: Res<Keybinds>,
    active: Res<ActivePad>,
    mut strings: ResMut<CarbonStrings>,
) {
    if !keybinds.is_changed() && !active.is_changed() && !strings.is_changed() {
        return;
    }
    for action in InputAction::ALL {
        let name = key_argument(action);
        let value = CarbonInline::emphasis(&action_key_label(&keybinds, *active, &strings, action));
        if strings.shared(&name) != Some(&value) {
            strings.set_shared(&name, value);
        }
    }
}

/// Shows each action's first binding wherever the UI names its key.
pub(super) fn sync_action_key_texts(
    keybinds: Res<Keybinds>,
    active: Res<ActivePad>,
    strings: Res<CarbonStrings>,
    mut texts: Query<(&super::components::ActionKeyText, &mut Text)>,
    added: Query<(), Added<super::components::ActionKeyText>>,
) {
    if !keybinds.is_changed() && !active.is_changed() && !strings.is_changed() && added.is_empty() {
        return;
    }
    for (key, mut text) in &mut texts {
        let label = action_key_label(&keybinds, *active, &strings, key.0);
        if text.0 != label {
            text.0 = label;
        }
    }
}

type SlotLabelFilter = (Without<KeybindsStatusText>, Without<KeybindsWarningText>);
type StatusFilter = (With<KeybindsStatusText>, Without<KeybindsWarningText>);
type WarningFilter = (With<KeybindsWarningText>, Without<KeybindsStatusText>);

/// Projects bindings and capture state onto the slot buttons and status line.
pub(super) fn sync_keybinds_view_model(
    keybinds: Res<Keybinds>,
    capture: Res<KeybindCapture>,
    status: Res<KeybindStatus>,
    active: Res<ActivePad>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<KeybindsViewModel>,
    mut labels: Query<(&KeybindSlotLabel, &mut Text), SlotLabelFilter>,
    mut status_lines: Query<&mut Text, StatusFilter>,
    mut warnings: Query<(&mut Text, &mut Node), WarningFilter>,
    added: Query<
        (),
        Or<(
            Added<KeybindSlotLabel>,
            Added<KeybindsStatusText>,
            Added<KeybindsWarningText>,
        )>,
    >,
) {
    if !keybinds.is_changed()
        && !capture.is_changed()
        && !status.is_changed()
        && !active.is_changed()
        && !strings.is_changed()
        && added.is_empty()
    {
        return;
    }
    if let Some(kind) = active.0 {
        view_model.pad = kind;
    }
    view_model.update(&keybinds, capture.0, &status, &strings);
    for (label, mut text) in &mut labels {
        let value = view_model.label(label.0.action, label.0.slot);
        if text.0 != value {
            text.0 = value.to_owned();
        }
    }
    for mut text in &mut status_lines {
        if text.0 != view_model.status {
            text.0.clone_from(&view_model.status);
        }
    }
    for (mut text, mut node) in &mut warnings {
        if text.0 != view_model.warning {
            text.0.clone_from(&view_model.warning);
        }
        let display = if view_model.warning.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
    }
}
