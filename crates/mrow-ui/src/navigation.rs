//! Keyboard navigation for Carbon windows.
//!
//! Every `window` is a modal `TabGroup`, so Bevy's tab navigation (Tab and
//! Shift+Tab, installed by Feathers) cycles through the controls of the window
//! that has focus. On top of that:
//!
//! - Arrow keys move focus to the nearest control in that direction inside
//!   the same window. Sliders and text fields keep Left and Right, and a field
//!   marked [`KeepsArrows`] all four. A dropdown opens on Enter only. With nothing further up or down, Up and
//!   Down scroll the window.
//! - What gets focus is scrolled into view. [`ScrollWindow`] scrolls without
//!   moving focus, for a controller's stick.
//! - [`TurnPage`] turns to the next or previous page of the topmost window,
//!   whose tabs are `Chooser::Page` or marked [`PageTab`].
//! - The topmost open window always holds focus: when a window opens, or the
//!   focused control disappears (its window closed), focus moves to the first
//!   control of the topmost visible window, or is cleared when none is open.
//!   This keeps Enter and Space from reaching hidden buttons. A window that
//!   was covered by another gets back the control that had focus in it.
//! - Focus is outlined once the player navigates without the mouse, until the
//!   next click.
//! - Enter and Space activate the focused control (Bevy's widgets), and the
//!   focused control shows a focus outline (Feathers `FocusIndicator`).
//!
//! A game can switch navigation off, for example while capturing a key to
//! rebind, with `CarbonNavigation::enabled`.

use bevy::{
    ecs::{entity::EntityHashMap, system::SystemParam},
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::{
        FocusCause, FocusedInput, InputFocus, InputFocusVisible, tab_navigation::TabIndex,
    },
    picking::hover::Hovered,
    prelude::*,
    text::EditableText,
    ui::UiGlobalTransform,
    ui_widgets::{
        Activate, Button, Checkbox, MenuAction, MenuButton, MenuEvent, ScrollArea, ScrollIntoView,
        Slider,
    },
    window::PrimaryWindow,
};

use crate::{
    CarbonReferenceTrigger, CarbonTab, Chooser,
    layout::CarbonWindow,
    reference::{CarbonReferenceCard, ReferenceCardContent},
};

/// Pixels an arrow key scrolls a window that has nothing to focus there.
const ARROW_SCROLL: f32 = 90.0;

/// On a text field, or around it: Up and Down are the field's own.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct KeepsArrows;

/// On a control that shows by itself that it has focus, without an outline:
/// pointing at it gives it focus, so only one is ever marked.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct FocusOnHover;

pub(crate) fn focus_on_hover(
    pointed: Query<(Entity, &Hovered), (With<FocusOnHover>, Changed<Hovered>)>,
    mut focus: ResMut<InputFocus>,
) {
    for (entity, hovered) in &pointed {
        if hovered.get() && focus.get() != Some(entity) {
            focus.set(entity, FocusCause::Navigated);
        }
    }
}

/// On a `CarbonTab` that shows a page of its window, for [`TurnPage`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PageTab;

/// Shows the next page of the topmost window, or the previous one.
#[derive(Message, Clone, Copy, Debug)]
pub struct TurnPage {
    pub forward: bool,
}

/// Scrolls the topmost window down by so many pixels.
#[derive(Message, Clone, Copy, Debug)]
pub struct ScrollWindow(pub f32);

/// Switches Carbon's keyboard navigation (arrow keys and automatic window
/// focus) on or off. Tab navigation is Bevy's and stays on.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarbonNavigation {
    pub enabled: bool,
}

impl Default for CarbonNavigation {
    fn default() -> Self {
        Self { enabled: true }
    }
}

type FocusableData = (
    Entity,
    Option<&'static TabIndex>,
    &'static InheritedVisibility,
    &'static UiGlobalTransform,
    &'static ComputedNode,
);

type WindowData = (
    Entity,
    &'static InheritedVisibility,
    Option<&'static GlobalZIndex>,
);

/// The open windows, and what stands in them.
#[derive(SystemParam)]
pub(crate) struct OpenWindows<'w, 's> {
    windows: Query<'w, 's, WindowData, With<CarbonWindow>>,
    markers: Query<'w, 's, (), With<CarbonWindow>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl OpenWindows<'_, '_> {
    fn topmost(&self) -> Option<Entity> {
        self.windows
            .iter()
            .filter(|(_, visibility, _)| visibility.get())
            .max_by_key(|(_, _, z)| z.map_or(0, |z| z.0))
            .map(|(entity, _, _)| entity)
    }

    fn enclosing(&self, entity: Entity) -> Option<Entity> {
        std::iter::once(entity)
            .chain(self.parents.iter_ancestors(entity))
            .find(|ancestor| self.markers.contains(*ancestor))
    }
}

/// Everything in a window that scrolls up and down.
#[derive(SystemParam)]
pub(crate) struct Scrolling<'w, 's> {
    areas: Query<
        'w,
        's,
        (
            Entity,
            &'static Node,
            &'static ComputedNode,
            &'static InheritedVisibility,
            &'static mut ScrollPosition,
        ),
        (With<ScrollArea>, Without<ReferenceCardContent>),
    >,
}

impl Scrolling<'_, '_> {
    /// Scrolls the area `near` stands in, or else the one with the most out
    /// of sight.
    fn scroll(&mut self, window: Entity, near: Option<Entity>, by: f32, open: &OpenWindows) {
        let hidden = |node: &ComputedNode| {
            (node.content_size.y - node.size.y).max(0.0) * node.inverse_scale_factor
        };
        let around: Vec<Entity> =
            near.map_or_else(Vec::new, |near| open.parents.iter_ancestors(near).collect());
        let area = self
            .areas
            .iter()
            .filter(|(entity, node, computed, visible, _)| {
                visible.get()
                    && node.overflow.y == OverflowAxis::Scroll
                    && hidden(computed) > 0.0
                    && open.enclosing(*entity) == Some(window)
            })
            .max_by(|a, b| {
                let rank = |entity| around.contains(&entity);
                (rank(a.0).cmp(&rank(b.0))).then(hidden(a.2).total_cmp(&hidden(b.2)))
            })
            .map(|(entity, ..)| entity);
        if let Some(area) = area
            && let Ok((_, _, computed, _, mut position)) = self.areas.get_mut(area)
        {
            position.0.y = (position.0.y + by).clamp(0.0, hidden(computed));
        }
    }
}

type ArrowTargets = Or<(
    With<Button>,
    With<Checkbox>,
    With<CarbonReferenceTrigger>,
    With<Slider>,
    With<EditableText>,
)>;

/// Moves focus with the arrow keys between controls of the focused window.
pub(crate) fn navigate_with_arrows(
    mut event: On<FocusedInput<KeyboardInput>>,
    settings: Res<CarbonNavigation>,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
    focusables: Query<FocusableData, Or<(With<TabIndex>, With<EditableText>)>>,
    arrow_targets: Query<(Has<Slider>, Has<EditableText>, Has<MenuButton>), ArrowTargets>,
    keeps: Query<(), With<KeepsArrows>>,
    primary: Query<(), With<PrimaryWindow>>,
    open: OpenWindows,
    mut scrolling: Scrolling,
) {
    let input = &event.input;
    if !settings.enabled || input.state != ButtonState::Pressed {
        return;
    }
    let direction = match input.key_code {
        KeyCode::ArrowUp => Vec2::NEG_Y,
        KeyCode::ArrowDown => Vec2::Y,
        KeyCode::ArrowLeft => Vec2::NEG_X,
        KeyCode::ArrowRight => Vec2::X,
        _ => return,
    };
    // A press bubbles up to the window unless the control uses it. A text
    // field and a dropdown take every arrow key, so they are asked themselves.
    let target = event.focused_entity;
    let bubbled = primary.contains(target);
    let Some(current) = (if bubbled { focus.get() } else { Some(target) }) else {
        return;
    };
    let Ok((slider, text, dropdown)) = arrow_targets.get(current) else {
        return;
    };
    if (text || dropdown) == bubbled {
        return;
    }
    let mut around = std::iter::once(current).chain(open.parents.iter_ancestors(current));
    if ((slider || text) && direction.x != 0.0) || around.any(|entity| keeps.contains(entity)) {
        return;
    }
    let Some(window) = open.enclosing(current) else {
        return;
    };
    let Ok((_, _, _, transform, node)) = focusables.get(current) else {
        return;
    };
    let from = node_rect(transform, node);
    let candidates: Vec<(Entity, Rect)> = focusables
        .iter()
        .filter(|(entity, index, visibility, _, node)| {
            *entity != current
                && index.is_none_or(|index| index.0 >= 0)
                && visibility.get()
                && node.size.min_element() > 0.0
                && open.enclosing(*entity) == Some(window)
        })
        .map(|(entity, _, _, transform, node)| (entity, node_rect(transform, node)))
        .collect();

    if let Some(next) = nearest_in_direction(from, &candidates, direction) {
        focus.set(next, FocusCause::Navigated);
        visible.0 = true;
        event.propagate(false);
    } else if direction.y != 0.0 {
        let by = direction.y * ARROW_SCROLL;
        scrolling.scroll(window, Some(current), by, &open);
    }
}

/// Arrow keys pass over a closed dropdown like any control, which Bevy's own
/// opens on them. Enter and Space open it.
pub(crate) fn keep_dropdown_closed(
    mut event: On<MenuEvent>,
    settings: Res<CarbonNavigation>,
    buttons: Query<(), With<MenuButton>>,
) {
    if settings.enabled
        && matches!(event.action, MenuAction::Open(_))
        && buttons.contains(event.source)
    {
        event.propagate(false);
    }
}

/// Brings what the player moved to into view.
pub(crate) fn scroll_to_focus(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    mut last: Local<Option<Entity>>,
    mut commands: Commands,
) {
    let current = focus.get().filter(|_| visible.0);
    if *last != current {
        *last = current;
        if let Some(entity) = current {
            commands.trigger(ScrollIntoView { entity });
        }
    }
}

/// Carries out [`ScrollWindow`]. An open reference card scrolls first.
pub(crate) fn scroll_window(
    mut requests: MessageReader<ScrollWindow>,
    card: Res<CarbonReferenceCard>,
    focus: Res<InputFocus>,
    open: OpenWindows,
    mut scrolling: Scrolling,
    mut cards: Query<(&mut ScrollPosition, &ComputedNode), With<ReferenceCardContent>>,
) {
    let by: f32 = requests.read().map(|request| request.0).sum();
    if by == 0.0 {
        return;
    }
    if card.is_open() {
        for (mut position, node) in &mut cards {
            let hidden = (node.content_size.y - node.size.y).max(0.0) * node.inverse_scale_factor;
            if hidden > 0.0 {
                position.0.y = (position.0.y + by).clamp(0.0, hidden);
                return;
            }
        }
    }
    if let Some(window) = open.topmost() {
        scrolling.scroll(window, focus.get(), by, &open);
    }
}

/// Carries out [`TurnPage`], as if the tab had been pressed.
pub(crate) fn turn_page(
    mut requests: MessageReader<TurnPage>,
    tabs: Query<(
        Entity,
        &CarbonTab,
        Has<PageTab>,
        Option<&Chooser>,
        &InheritedVisibility,
        &UiGlobalTransform,
        &ComputedNode,
    )>,
    open: OpenWindows,
    mut focus: ResMut<InputFocus>,
    mut visible: ResMut<InputFocusVisible>,
    mut commands: Commands,
) {
    let Some(forward) = requests.read().last().map(|request| request.forward) else {
        return;
    };
    let Some(window) = open.topmost() else {
        return;
    };
    let mut row: Vec<_> = tabs
        .iter()
        .filter(|(entity, _, marked, chooser, visibility, _, node)| {
            (*marked || *chooser == Some(&Chooser::Page))
                && visibility.get()
                && node.size.min_element() > 0.0
                && open.enclosing(*entity) == Some(window)
        })
        .map(|(entity, tab, _, _, _, transform, _)| (entity, tab.selected, transform.translation))
        .collect();
    row.sort_by(|a, b| (a.2.y.total_cmp(&b.2.y)).then(a.2.x.total_cmp(&b.2.x)));
    let Some(shown) = row.iter().position(|(_, selected, _)| *selected) else {
        return;
    };
    let step = if forward { 1 } else { row.len() - 1 };
    let (next, ..) = row[(shown + step) % row.len()];
    if row.len() > 1 {
        // What had focus goes out of sight with its page.
        focus.set(next, FocusCause::Navigated);
        visible.0 = true;
        commands.trigger(Activate { entity: next });
    }
}

/// A click puts the outline away.
pub(crate) fn hide_focus_on_click(
    mouse: Res<ButtonInput<MouseButton>>,
    mut visible: ResMut<InputFocusVisible>,
) {
    if visible.0 && mouse.get_just_pressed().next().is_some() {
        visible.0 = false;
    }
}

/// Keeps focus inside the topmost visible window: gives it to the control
/// that had it there before, or to the window's first, when focus is outside
/// every visible window, and clears focus when no window is open.
pub(crate) fn keep_focus_in_open_window(
    settings: Res<CarbonNavigation>,
    mut focus: ResMut<InputFocus>,
    open: OpenWindows,
    focusables: Query<(Entity, &TabIndex, &InheritedVisibility)>,
    visibility: Query<&InheritedVisibility>,
    children: Query<&Children>,
    primary: Query<(), With<PrimaryWindow>>,
    // What last had focus in each window still open.
    mut last: Local<EntityHashMap<Entity>>,
) {
    if !settings.enabled {
        return;
    }
    let topmost = open.topmost();
    let shown = |entity| {
        visibility
            .get(entity)
            .is_ok_and(|visibility| visibility.get())
    };
    last.retain(|window, _| shown(*window));

    let current = focus.get().filter(|entity| !primary.contains(*entity));
    // Any visible part of the topmost window may hold focus, including the
    // text field inside a number input, which has no tab index of its own.
    let inside = |entity| shown(entity) && open.enclosing(entity) == topmost;
    if let Some(current) = current.filter(|entity| inside(*entity)) {
        if let Some(window) = topmost
            && last.get(&window) != Some(&current)
        {
            last.insert(window, current);
        }
        return;
    }

    let next = topmost.and_then(|window| {
        (last.get(&window).copied())
            .filter(|entity| inside(*entity))
            .or_else(|| first_focusable(window, &focusables, &children))
    });
    match next {
        Some(next) => focus.set(next, FocusCause::Navigated),
        None if current.is_some() => focus.clear(),
        None => {}
    }
}

/// The first visible control in `root`'s subtree, in tab order and then tree
/// order.
fn first_focusable(
    root: Entity,
    focusables: &Query<(Entity, &TabIndex, &InheritedVisibility)>,
    children: &Query<&Children>,
) -> Option<Entity> {
    children
        .iter_descendants_depth_first(root)
        .filter_map(|entity| focusables.get(entity).ok())
        .filter(|(_, index, visibility)| index.0 >= 0 && visibility.get())
        .min_by_key(|(_, index, _)| index.0)
        .map(|(entity, _, _)| entity)
}

fn node_rect(transform: &UiGlobalTransform, node: &ComputedNode) -> Rect {
    Rect::from_center_size(transform.translation, node.size)
}

/// The candidate nearest to `from` in `direction` (a unit axis in screen
/// space, +y down). Candidates behind or level with `from` are skipped;
/// sideways offset counts double so the choice stays in line.
fn nearest_in_direction(
    from: Rect,
    candidates: &[(Entity, Rect)],
    direction: Vec2,
) -> Option<Entity> {
    let origin = from.center();
    candidates
        .iter()
        .filter_map(|(entity, rect)| {
            let delta = rect.center() - origin;
            let along = delta.dot(direction);
            // Ignore controls on the same row (or column) for this direction.
            let extent = (from.size() + rect.size()).dot(direction.abs()) * 0.25;
            if along <= extent {
                return None;
            }
            let sideways = delta.perp_dot(direction).abs();
            Some((*entity, along + sideways * 2.0))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(entity, _)| entity)
}
