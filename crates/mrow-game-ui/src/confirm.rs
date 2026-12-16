//! Buttons whose action needs a second activation: the first arms the
//! button and changes its label to ask for confirmation; activating it again
//! within `CONFIRM_SECONDS` carries out the action. Used for resets that
//! cannot be undone, where a separate dialog would be heavier than the
//! action deserves.
//!
//! The button's own `Activate` observer calls `confirm_activation` and acts
//! only when it returns true; `confirm_button_projection` disarms buttons that
//! time out and keeps the label in step.

use bevy::prelude::*;
use mrow_ui::{CarbonButtonTone, CarbonText, action_button};

/// How long an armed button waits for the confirming activation.
const CONFIRM_SECONDS: f32 = 4.0;

/// A button that asks for a second activation (see the module docs).
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct ConfirmButton {
    /// Strings key of the label shown normally.
    label: &'static str,
    /// Strings key of the label shown while armed.
    confirm: &'static str,
    /// Seconds of real time left to confirm; `None` while not armed.
    armed: Option<f32>,
}

/// An `action_button` that needs confirming; attach an `Activate` observer
/// that calls `confirm_activation`.
pub(super) fn confirm_button(
    label: &'static str,
    confirm: &'static str,
    tone: CarbonButtonTone,
) -> impl Scene {
    bsn! {
        @action_button(label, tone)
        ConfirmButton { label, confirm, armed: None }
    }
}

/// Handles an activation of confirm button `entity`: arms it and returns
/// false, or, if it was armed, disarms it and returns true so the caller
/// carries out the action.
pub(super) fn confirm_activation(confirms: &mut Query<&mut ConfirmButton>, entity: Entity) -> bool {
    let Ok(mut button) = confirms.get_mut(entity) else {
        return false;
    };
    if button.armed.take().is_some() {
        true
    } else {
        button.armed = Some(CONFIRM_SECONDS);
        false
    }
}

/// Counts down armed buttons and shows each button's current label.
pub(super) fn confirm_button_projection(
    time: Res<Time<Real>>,
    mut buttons: Query<(Entity, &mut ConfirmButton)>,
    children: Query<&Children>,
    mut labels: Query<&mut CarbonText>,
) {
    for (entity, mut button) in &mut buttons {
        if let Some(left) = button.armed {
            let left = left - time.delta_secs();
            button.armed = (left > 0.0).then_some(left);
        }
        let key = if button.armed.is_some() {
            button.confirm
        } else {
            button.label
        };
        for descendant in children.iter_descendants(entity) {
            if let Ok(mut label) = labels.get_mut(descendant)
                && label.0 != key
            {
                label.0 = key;
            }
        }
    }
}
