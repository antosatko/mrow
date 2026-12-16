//! Reference card systems: trigger clicks, hover tracking, keyboard and scroll
//! input, projection, and positioning.

use crate::strings::CarbonText;
use bevy::{
    feathers::focus::FocusIndicator,
    input::mouse::{MouseScrollUnit, MouseWheel},
    input_focus::{InputFocus, InputFocusVisible, tab_navigation::TabIndex},
    picking::{cursor::EntityCursor, events::PointerClick, hover::Hovered, pointer::PointerButton},
    prelude::*,
    ui::UiGlobalTransform,
    ui_widgets::{Activate, Button},
    window::{PrimaryWindow, SystemCursorIcon},
};

use super::*;
use crate::{
    CarbonButtonTone, CarbonHighlight, CarbonIcon, CarbonInline, CarbonRichText, CarbonTerm,
    CarbonTextTone, CarbonTheme,
    markup::{CarbonReferenceIndex, Markup, MarkupContext},
    rich_text::rich_text_links,
    strings::CarbonStrings,
    theme::CarbonButtonStyle,
    widgets::{CARBON_ICON_ATLAS_PATH, GlyphTone, carbon_icon},
};

/// Click handler for terms, tip markers, and links inside the card: a link
/// navigates the card, a trigger pins (or unpins) its card.
pub(crate) fn reference_click(
    mut click: On<PointerClick>,
    targets: Query<(&CarbonReferenceTrigger, &ReferenceLink)>,
    mut card: ResMut<CarbonReferenceCard>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let entity = click.entity;
    let Ok((trigger, link)) = targets.get(entity) else {
        return;
    };
    if let Some(next) = link.0 {
        card.navigate(*next);
        click.propagate(false);
    } else if let Some(entry) = trigger.0 {
        card.toggle_pin(entity, entry);
        click.propagate(false);
    }
}

/// Opens the card after a hover dwell and closes unpinned cards shortly after
/// the pointer leaves both the trigger and the card.
pub(crate) fn track_reference_hover(
    time: Res<Time<Real>>,
    mut card: ResMut<CarbonReferenceCard>,
    triggers: Query<(
        Entity,
        &CarbonReferenceTrigger,
        &Hovered,
        &ComputedNode,
        &InheritedVisibility,
    )>,
    roots: Query<&Hovered, With<ReferenceCardRoot>>,
    focus: Res<InputFocus>,
    focus_visible: Res<InputFocusVisible>,
) {
    // A trigger focused from the keyboard opens its card at once, as in the
    // design; it stays open while focused.
    let focused = focus.get().filter(|_| focus_visible.0).and_then(|entity| {
        triggers
            .get(entity)
            .ok()
            .and_then(|(entity, trigger, _, _, _)| trigger.0.map(|entry| (entity, entry)))
    });

    // Nested triggers (a price inside a resource cell) are all hovered; the
    // smallest one is what the pointer is actually on.
    let hovered = triggers
        .iter()
        .filter(|(_, _, hovered, _, visible)| hovered.get() && visible.get())
        .filter_map(|(entity, trigger, _, node, _)| trigger.0.map(|entry| (entity, entry, node)))
        .min_by(|a, b| area(a.2).total_cmp(&area(b.2)))
        .map(|(entity, entry, _)| (entity, entry));
    let on_card = roots.iter().any(Hovered::get);
    let delta = time.delta_secs();

    // Timers tick every frame; only opening and closing change what is shown.
    let state = card.bypass_change_detection();
    let mut changed = false;
    state.hovered_trigger = hovered.map(|(entity, _)| entity);

    // A trigger that disappears (its window closed) takes the card with it.
    if let Some(trigger) = state.trigger
        && !triggers
            .get(trigger)
            .is_ok_and(|(_, _, _, _, visible)| visible.get())
    {
        state.close();
        changed = true;
    }

    if let Some((entity, entry)) = focused
        && state.trigger != Some(entity)
        && hovered.is_none()
    {
        state.open(entity, entry, false);
        changed = true;
    }

    match hovered {
        Some((entity, entry)) if state.trigger != Some(entity) => {
            let elapsed = match state.dwell {
                Some((dwelt, elapsed)) if dwelt == entity => elapsed + delta,
                _ => delta,
            };
            if elapsed >= OPEN_DELAY_SECONDS {
                state.open(entity, entry, false);
                changed = true;
            } else {
                state.dwell = Some((entity, elapsed));
            }
        }
        _ => state.dwell = None,
    }

    let on_trigger = state.trigger.is_some()
        && (state.hovered_trigger == state.trigger
            || focused.map(|(entity, _)| entity) == state.trigger);
    if state.is_open() && !state.pinned && !on_card && !on_trigger {
        state.close_elapsed += delta;
        if state.close_elapsed >= CLOSE_DELAY_SECONDS {
            state.close();
            changed = true;
        }
    } else {
        state.close_elapsed = 0.0;
    }

    if changed {
        card.set_changed();
    }
}

fn area(node: &ComputedNode) -> f32 {
    node.size.x * node.size.y
}

/// Escape steps back or closes, a press outside the card closes it, and the
/// mouse wheel scrolls its content. Runs after the game's own input, which
/// should leave Escape and right-click alone while `is_open` is true.
pub(crate) fn handle_reference_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut card: ResMut<CarbonReferenceCard>,
    roots: Query<&Hovered, With<ReferenceCardRoot>>,
    mut content: Query<(&mut ScrollPosition, &ComputedNode), With<ReferenceCardContent>>,
) {
    if !card.is_open() {
        wheel.clear();
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        if !card.back() {
            card.close();
        }
        wheel.clear();
        return;
    }
    let on_card = roots.iter().any(Hovered::get);
    let pressed = mouse.any_just_pressed([MouseButton::Left, MouseButton::Right]);
    if pressed && !on_card && card.hovered_trigger != card.trigger {
        card.close();
    }

    let scroll: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y * SCROLL_LINE_PIXELS,
            MouseScrollUnit::Pixel => event.y,
        })
        .sum();
    if on_card && scroll != 0.0 {
        for (mut position, node) in &mut content {
            let overflow = (node.content_size.y - node.size.y).max(0.0) * node.inverse_scale_factor;
            position.0.y = (position.0.y - scroll).clamp(0.0, overflow);
        }
    }
}

type PartData = (
    &'static ReferencePart,
    Option<&'static mut Node>,
    Option<&'static mut Text>,
    Option<&'static mut TextColor>,
    Option<&'static mut ImageNode>,
    Option<&'static mut CarbonRichText>,
);

/// Fills the card's parts from the current entry whenever it changes.
pub(crate) fn project_reference_card(
    card: Res<CarbonReferenceCard>,
    glossary: Res<CarbonGlossary>,
    reveal: Res<CarbonReveal>,
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    theme: Res<CarbonTheme>,
    mut parts: Query<PartData>,
    mut content: Query<&mut ScrollPosition, With<ReferenceCardContent>>,
) {
    if !card.is_changed() && !glossary.is_changed() && !reveal.is_changed() && !strings.is_changed()
    {
        return;
    }
    let Some(entry) = card.current else {
        return;
    };
    let resolved = entry.resolve(&ReferenceText {
        strings: &strings,
        index: &index,
        reveal: &reveal,
    });
    let known = resolved.known;
    let paragraphs = &resolved.paragraphs;
    let highlight = theme.highlight(entry.highlight);

    for (part, node, text, color, image, rich) in &mut parts {
        let shown = match *part {
            ReferencePart::Back => Some(!card.history.is_empty()),
            ReferencePart::Paragraph(index) => Some(index < paragraphs.len()),
            ReferencePart::Facts => Some(!resolved.facts.is_empty()),
            ReferencePart::FactRow(index) => Some(index < resolved.facts.len()),
            ReferencePart::Related => Some(!resolved.related.0.is_empty()),
            ReferencePart::Glossary => Some(known && glossary.contains(&entry)),
            _ => None,
        };
        if let (Some(shown), Some(mut node)) = (shown, node) {
            let display = if shown { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
        }

        let value = match *part {
            ReferencePart::Category => Some(resolved.category.as_str()),
            ReferencePart::Title => Some(resolved.title.as_str()),
            ReferencePart::FactsTitle => Some(resolved.facts_title.as_str()),
            ReferencePart::FactLabel(index) => resolved.facts.get(index).map(|f| f.0.as_str()),
            ReferencePart::FactValue(index) => resolved.facts.get(index).map(|f| f.1.as_str()),
            _ => None,
        };
        if let (Some(value), Some(mut text)) = (value, text)
            && text.0 != value
        {
            text.0 = value.to_owned();
        }

        if *part == ReferencePart::Title
            && let Some(mut color) = color
        {
            color.0 = highlight;
        }
        if *part == ReferencePart::Icon
            && let Some(mut image) = image
        {
            image.rect = Some(entry.icon.atlas_rect());
            image.color = highlight;
        }

        let line = match *part {
            ReferencePart::Paragraph(index) => paragraphs.get(index).cloned(),
            ReferencePart::RelatedLine => Some(resolved.related.clone()),
            _ => None,
        };
        if let (Some(line), Some(mut rich)) = (line, rich) {
            if *rich != line {
                *rich = line;
            }
        }
    }
    // A newly shown entry starts at the top.
    for mut position in &mut content {
        position.0 = Vec2::ZERO;
    }
}

/// Places the open card beside its trigger and shows it once it is in place.
pub(crate) fn position_reference_card(
    mut card: ResMut<CarbonReferenceCard>,
    windows: Query<&Window, With<PrimaryWindow>>,
    triggers: Query<(&UiGlobalTransform, &ComputedNode), Without<ReferenceCardRoot>>,
    mut roots: Query<(&mut Node, &mut Visibility, &ComputedNode), With<ReferenceCardRoot>>,
) {
    let window = windows.single().map_or(Vec2::splat(f32::MAX), |window| {
        Vec2::new(window.width(), window.height())
    });
    let anchor = card
        .trigger
        .filter(|_| card.is_open())
        .and_then(|trigger| triggers.get(trigger).ok());

    for (mut node, mut visibility, computed) in &mut roots {
        let Some((transform, trigger_node)) = anchor else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        // Layout values are physical pixels; Node offsets are logical.
        let scale = trigger_node.inverse_scale_factor;
        let center = transform.translation * scale;
        let half = trigger_node.size * scale * 0.5;
        let (trigger_top, trigger_bottom) = (center.y - half.y, center.y + half.y);
        let size = computed.size * computed.inverse_scale_factor;

        let side = *card.bypass_change_detection().side.get_or_insert_with(|| {
            let below_fits = trigger_bottom + CARD_GAP + size.y <= window.y - CARD_MARGIN;
            let above_fits = trigger_top - CARD_GAP - size.y >= CARD_MARGIN;
            if below_fits || !above_fits {
                CardSide::Below
            } else {
                CardSide::Above
            }
        });

        let max_left = (window.x - size.x - CARD_MARGIN).max(CARD_MARGIN);
        let left = px((center.x - half.x).clamp(CARD_MARGIN, max_left));
        // Anchor the edge facing the trigger so changing entries grows the
        // card away from it.
        let (top, bottom, max_height) = match side {
            CardSide::Below => {
                let top = trigger_bottom + CARD_GAP;
                (px(top), Val::Auto, window.y - CARD_MARGIN - top)
            }
            CardSide::Above => {
                let bottom = trigger_top - CARD_GAP;
                (Val::Auto, px(window.y - bottom), bottom - CARD_MARGIN)
            }
        };
        let max_height = px(max_height.max(120.0));

        let moved = node.left != left || node.top != top || node.bottom != bottom;
        if moved || node.max_height != max_height {
            node.left = left;
            node.top = top;
            node.bottom = bottom;
            node.max_height = max_height;
        }
        // A card that just moved is laid out at its new place next frame.
        if !(moved && *visibility == Visibility::Hidden) {
            visibility.set_if_neq(Visibility::Visible);
        }
    }
}
