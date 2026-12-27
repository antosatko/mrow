//! What pressing and sliding things in the car editor does.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, ValueChange},
};

use super::{
    CarEditorState, ColorSliderKind, EditedCar, EditorButton, EditorPage, from_hsla, paint_of,
    painted, to_hsla,
};
use crate::components::Pointed;
use mrow_gameplay::parts::{CustomCar, Paint, SWATCHES};

pub(crate) fn track_hovered_card(
    buttons: Query<(Entity, &EditorButton, &Hovered)>,
    pointed: Pointed,
    mut state: ResMut<CarEditorState>,
) {
    let cards = buttons
        .iter()
        .filter_map(|(entity, button, hovered)| match button {
            EditorButton::Card(index) => Some((entity, *index, hovered.get())),
            _ => None,
        });
    let hovered = pointed.find(cards);
    if state.hovered != hovered {
        state.hovered = hovered;
    }
}

pub(crate) fn press_editor_button(
    activate: On<Activate>,
    buttons: Query<&EditorButton>,
    mut state: ResMut<CarEditorState>,
    mut edited: EditedCar,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let mut car = edited.get();
    match *button {
        EditorButton::Open(open) => state.open = open,
        EditorButton::Page(page) => {
            // Painting goes on with the part just fitted, or the other way.
            if page != state.page {
                match (page, state.target) {
                    (EditorPage::Parts, Some(target)) => state.slot = target,
                    _ => state.second = false,
                }
            }
            state.page = page;
        }
        EditorButton::Slot(slot) => state.slot = slot,
        EditorButton::Card(index) => {
            let slot = state.slot;
            if let Some(part) = slot.parts().get(index)
                && CustomCar::unlocked(slot, part)
            {
                car.fit(slot, part.key);
            }
        }
        EditorButton::Target(target) => {
            state.target = target;
            state.second &= target.is_none_or(|slot| slot.patterned());
        }
        EditorButton::Second(second) => state.second = second,
        EditorButton::Swatch(index) => {
            if let Some(color) = SWATCHES.get(index) {
                state.color = to_hsla(*color);
                recolor(&mut car, &state);
            }
        }
        EditorButton::Finish(finish) => repaint(&mut car, &state, |paint| paint.finish = finish),
        EditorButton::Pattern(pattern) => {
            repaint(&mut car, &state, |paint| paint.pattern = pattern);
        }
    }
    edited.set(car);
}

pub(crate) fn slide_color(
    change: On<ValueChange<f32>>,
    sliders: Query<&ColorSliderKind>,
    mut state: ResMut<CarEditorState>,
    mut edited: EditedCar,
) {
    let Ok(kind) = sliders.get(change.source) else {
        return;
    };
    match kind {
        ColorSliderKind::Hue => state.color.hue = change.value,
        ColorSliderKind::Saturation => state.color.saturation = change.value,
        ColorSliderKind::Lightness => state.color.lightness = change.value,
    }
    let mut car = edited.get();
    recolor(&mut car, &state);
    edited.set(car);
}

/// Puts the colour being worked on on the car.
fn recolor(car: &mut CustomCar, state: &CarEditorState) {
    let color = from_hsla(state.color);
    repaint(car, state, |paint| {
        if state.second {
            paint.second = color;
        } else {
            paint.color = color;
        }
    });
}

/// Changes the paint of what is being painted. A whole car gets one paint,
/// whatever its parts had before.
fn repaint(car: &mut CustomCar, state: &CarEditorState, change: impl Fn(&mut Paint)) {
    let mut paint = paint_of(car, state.target);
    change(&mut paint);
    for slot in painted(state.target) {
        car.set_paint(slot, paint);
    }
}
