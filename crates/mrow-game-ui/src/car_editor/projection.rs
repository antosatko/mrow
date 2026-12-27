//! Draws the car editor's ViewModel.

use bevy::{feathers::controls::SliderBaseColor, prelude::*, ui_widgets::SliderValue};
use mrow_ui::{CarbonRichText, CarbonTab, CarbonTheme, show_node};

use super::{
    CarEditorViewModel, ColorSliderKind, EditorBox, EditorButton, EditorLine, EditorPage, paint_of,
};

type Boxes = (
    &'static EditorBox,
    &'static mut Node,
    &'static mut Visibility,
    Option<&'static mut BackgroundColor>,
    Option<&'static mut BorderColor>,
    Option<&'static mut ImageNode>,
);

#[allow(clippy::too_many_arguments)]
pub(crate) fn car_editor_projection(
    mut commands: Commands,
    view_model: Res<CarEditorViewModel>,
    theme: Res<CarbonTheme>,
    assets: Res<AssetServer>,
    added: Query<(), Added<EditorBox>>,
    mut tabs: Query<(&EditorButton, &mut CarbonTab)>,
    mut boxes: Query<Boxes>,
    mut swatches: Query<(&EditorButton, &mut BorderColor), Without<EditorBox>>,
    mut lines: Query<(&EditorLine, &mut CarbonRichText)>,
    mut sliders: Query<(Entity, &ColorSliderKind, &SliderValue, &mut SliderBaseColor)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let vm = &*view_model;
    let paint = paint_of(&vm.car, vm.target);
    for (button, mut tab) in &mut tabs {
        let selected = match *button {
            EditorButton::Open(open) => open == vm.open,
            EditorButton::Page(page) => page == vm.page,
            EditorButton::Slot(slot) => slot == vm.slot,
            EditorButton::Target(target) => target == vm.target,
            EditorButton::Second(second) => second == vm.second,
            EditorButton::Finish(finish) => finish == paint.finish,
            EditorButton::Pattern(pattern) => pattern == paint.pattern,
            EditorButton::Card(_) | EditorButton::Swatch(_) => false,
        };
        tab.set_if_neq(CarbonTab { selected });
    }
    let chosen = super::from_hsla(vm.color);
    for (button, mut border) in &mut swatches {
        if let EditorButton::Swatch(index) = *button {
            let on = mrow_gameplay::parts::SWATCHES[index] == chosen;
            let color = if on { theme.ink } else { Color::NONE };
            border.set_if_neq(BorderColor::all(color));
        }
    }
    let parts = vm.slot.parts();
    for (part, mut node, mut visibility, background, border, image) in &mut boxes {
        let mut fill = None;
        let mut line = None;
        let shown = match *part {
            EditorBox::Designer => !vm.open,
            EditorBox::Editor => vm.open,
            EditorBox::Parts => vm.page == EditorPage::Parts,
            EditorBox::Paint => vm.page == EditorPage::Paint,
            EditorBox::Patterns => vm.target.is_none_or(|slot| slot.patterned()),
            EditorBox::Card(index) => {
                let hovered = vm.hovered == Some(index);
                let fitted = vm.car.index(vm.slot) == index;
                fill = Some(if fitted || hovered {
                    theme.panel_raised
                } else {
                    theme.panel_alt
                });
                line = Some(if fitted { theme.accent } else { theme.line });
                index < parts.len()
            }
            EditorBox::Icon(index) => {
                let part = parts.get(index).filter(|part| part.model);
                if let (Some(part), Some(mut image)) = (part, image) {
                    let path = format!("parts/icons/{}-{}.png", vm.slot.key(), part.key);
                    let picture = assets.load(path);
                    if image.image != picture {
                        image.image = picture;
                    }
                }
                part.is_some()
            }
            EditorBox::Sample => {
                fill = Some(vm.color.into());
                true
            }
            EditorBox::Pip(stat, level) => {
                let (_, now, tried) = vm.levels[stat.index()];
                fill = Some(if level <= now.min(tried) {
                    theme.bar.lighter(0.14)
                } else if level <= tried {
                    theme.positive
                } else if level <= now {
                    theme.danger
                } else {
                    theme.line
                });
                true
            }
        };
        show_node(&mut node, shown);
        // Out of reach of the keyboard as well.
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let (Some(mut background), Some(fill)) = (background, fill) {
            background.set_if_neq(BackgroundColor(fill));
        }
        if let (Some(mut border), Some(line)) = (border, line) {
            border.set_if_neq(BorderColor::all(line));
        }
    }
    for (kind, mut line) in &mut lines {
        if let Some((_, value)) = vm.lines.iter().find(|(text, _)| text == kind)
            && *line != *value
        {
            line.clone_from(value);
        }
    }
    for (slider, kind, value, mut base) in &mut sliders {
        let next = match kind {
            ColorSliderKind::Hue => vm.color.hue,
            ColorSliderKind::Saturation => vm.color.saturation,
            ColorSliderKind::Lightness => vm.color.lightness,
        };
        if value.0 != next {
            commands.entity(slider).insert(SliderValue(next));
        }
        if base.0 != Color::Hsla(vm.color) {
            base.0 = Color::Hsla(vm.color);
        }
    }
}
