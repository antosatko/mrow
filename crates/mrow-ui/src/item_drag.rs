//! Dragging items onto drop targets, with the mouse or the keyboard.
//!
//! A `CarbonDragItem` (an item tile) can be dragged with the primary mouse
//! button onto any `CarbonDropTarget` (a grid, a gear slot). Releasing it over
//! a target triggers [`CarbonItemDropped`] on that target; the owning screen
//! observes it and requests the move. Carbon never moves the item between
//! containers itself: projection redraws it where the model puts it.
//!
//! From the keyboard, Enter or Space on a focused item picks it up, and Enter
//! or Space on a focused drop target (or on another item inside one) drops it
//! there. Escape, or the item disappearing, cancels.
//!
//! While a mouse drag is in progress the item follows the pointer above every
//! window and ignores picking, so the target under it receives the hover and
//! the drop. The target under the pointer (or holding keyboard focus) gets
//! an accent border. Give targets a border width in their `Node` (Carbon's
//! item grid and gear slots have one); the border is transparent otherwise.
//! A border, not an outline, so it does not clash with the focus outline.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::{FocusedInput, InputFocus},
    picking::{
        cursor::{EntityCursor, OverrideCursor},
        events::{
            PointerDrag, PointerDragDrop, PointerDragEnd, PointerDragEnter, PointerDragLeave,
            PointerDragStart,
        },
        pointer::PointerButton,
    },
    prelude::*,
    ui::{ComputedNode, OverrideClip, UiGlobalTransform, UiTransform, Val2},
    ui_widgets::Activate,
    window::{PrimaryWindow, SystemCursorIcon},
};

use crate::CarbonTheme;

/// Draws the dragged item above every Carbon window.
const LIFTED_Z_INDEX: i32 = 10_000;
/// How far the pointer moves with an item pressed before it is a drag, in UI
/// units; less is a click by an unsteady hand.
const DRAG_THRESHOLD: f32 = 5.0;
/// A keyboard-held item is raised by this much, in UI units.
const KEYBOARD_LIFT: f32 = -6.0;

/// An item tile that can be dragged onto a [`CarbonDropTarget`].
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(Pickable, UiTransform)]
pub struct CarbonDragItem;

/// A place items can be dropped on. Observe [`CarbonItemDropped`] on it.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(BorderColor)]
pub struct CarbonDropTarget;

/// `item` (a [`CarbonDragItem`]) was dropped on `target`.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct CarbonItemDropped {
    #[event_target]
    pub target: Entity,
    pub item: Entity,
}

/// The drag in progress, if any. Screens may read it, for example to
/// highlight or expand a target while something is dragged over it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarbonItemDrag {
    /// The item being dragged or held.
    pub item: Option<Entity>,
    /// The drop target under the pointer, or holding focus while an item is
    /// held from the keyboard.
    pub over: Option<Entity>,
    /// What the pointer is on within `over`.
    over_part: Option<Entity>,
    /// The item pressed, until the pointer has moved far enough to drag it.
    pressed: Option<Entity>,
    /// Pointer travel since the drag started, in UI units (logical pixels
    /// divided by `UiScale`, the unit `UiTransform` offsets use).
    offset: Vec2,
    /// Where the item's parent was laid out when the drag started, in
    /// UI units. If the layout moves the parent during the drag (a
    /// panel opening above it, scrolling), the item is shifted back so it
    /// stays under the pointer.
    anchor: Option<Vec2>,
    /// Held from the keyboard rather than dragged with the mouse.
    keyboard: bool,
    /// Dropped by activating a target button; the drag ends at the next
    /// projection, after every observer of that activation has seen it as
    /// a drop rather than a press.
    finished: bool,
}

impl CarbonItemDrag {
    pub fn is_active(&self) -> bool {
        self.item.is_some()
    }

    fn cancel(&mut self) {
        *self = Self::default();
    }

    fn is_mouse_drag(&self) -> bool {
        self.is_active() && !self.keyboard
    }
}

/// Marks an item drawn above the windows while dragged.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Lifted;

/// `entity` or its nearest ancestor with component `T`.
fn find_up<T: Component>(
    entity: Entity,
    parents: &Query<&ChildOf>,
    matching: &Query<(), With<T>>,
) -> Option<Entity> {
    std::iter::once(entity)
        .chain(parents.iter_ancestors(entity))
        .find(|candidate| matching.contains(*candidate))
}

pub(crate) fn start_item_drag(
    start: On<PointerDragStart>,
    parents: Query<&ChildOf>,
    items: Query<(), With<CarbonDragItem>>,
    mut drag: ResMut<CarbonItemDrag>,
) {
    if start.button != PointerButton::Primary || start.entity != start.original_event_target() {
        return;
    }
    if let Some(item) = find_up(start.entity, &parents, &items) {
        *drag = CarbonItemDrag {
            pressed: Some(item),
            ..default()
        };
    }
}

pub(crate) fn move_item_drag(
    moved: On<PointerDrag>,
    parents: Query<&ChildOf>,
    items: Query<(), With<CarbonDragItem>>,
    mut drag: ResMut<CarbonItemDrag>,
    mut cursor: ResMut<OverrideCursor>,
    ui_scale: Res<UiScale>,
) {
    if moved.button != PointerButton::Primary
        || moved.entity != moved.original_event_target()
        || drag.keyboard
    {
        return;
    }
    let held = drag.item.or(drag.pressed);
    if held.is_none() || find_up(moved.entity, &parents, &items) != held {
        return;
    }
    drag.offset += pointer_delta_in_ui_units(moved.delta, ui_scale.0);
    if !drag.is_active() && drag.offset.length() >= DRAG_THRESHOLD {
        drag.item = drag.pressed.take();
        cursor.0 = Some(EntityCursor::System(SystemCursorIcon::Grabbing));
    }
}

pub(crate) fn enter_drop_target(
    enter: On<PointerDragEnter>,
    parents: Query<&ChildOf>,
    targets: Query<(), With<CarbonDropTarget>>,
    mut drag: ResMut<CarbonItemDrag>,
) {
    let dragging = drag.is_active() || drag.pressed.is_some();
    if enter.entity != enter.original_event_target() || !dragging || drag.keyboard {
        return;
    }
    if let Some(target) = find_up(enter.entity, &parents, &targets) {
        drag.over = Some(target);
        drag.over_part = Some(enter.entity);
    }
}

pub(crate) fn leave_drop_target(leave: On<PointerDragLeave>, mut drag: ResMut<CarbonItemDrag>) {
    if leave.entity != leave.original_event_target() || drag.keyboard {
        return;
    }
    // Moving on within a target enters its next part before leaving this one.
    if drag.over_part == Some(leave.entity) {
        drag.over = None;
        drag.over_part = None;
    }
}

pub(crate) fn drop_item(
    dropped: On<PointerDragDrop>,
    parents: Query<&ChildOf>,
    targets: Query<(), With<CarbonDropTarget>>,
    items: Query<(), With<CarbonDragItem>>,
    drag: Res<CarbonItemDrag>,
    mut commands: Commands,
) {
    if dropped.button != PointerButton::Primary || dropped.entity != dropped.original_event_target()
    {
        return;
    }
    let target = find_up(dropped.entity, &parents, &targets);
    let item = find_up(dropped.dropped, &parents, &items);
    if let (Some(target), Some(item)) = (target, item)
        && drag.is_mouse_drag()
        && drag.item == Some(item)
    {
        commands.trigger(CarbonItemDropped { target, item });
    }
}

pub(crate) fn end_item_drag(
    end: On<PointerDragEnd>,
    mut drag: ResMut<CarbonItemDrag>,
    mut cursor: ResMut<OverrideCursor>,
) {
    if end.button != PointerButton::Primary
        || end.entity != end.original_event_target()
        || drag.keyboard
    {
        return;
    }
    if drag.is_mouse_drag() {
        release_cursor(&mut cursor);
    }
    drag.cancel();
}

fn release_cursor(cursor: &mut OverrideCursor) {
    if cursor.0 == Some(EntityCursor::System(SystemCursorIcon::Grabbing)) {
        cursor.0 = None;
    }
}

/// Observes focused keyboard input on the primary window, where it bubbles.
pub(crate) fn setup_keyboard_item_drag(
    mut commands: Commands,
    windows: Query<Entity, With<PrimaryWindow>>,
) {
    for window in &windows {
        commands.entity(window).observe(keyboard_item_drag);
    }
}

fn keyboard_item_drag(
    mut input: On<FocusedInput<KeyboardInput>>,
    parents: Query<&ChildOf>,
    items: Query<(), With<CarbonDragItem>>,
    targets: Query<(), With<CarbonDropTarget>>,
    mut drag: ResMut<CarbonItemDrag>,
    mut commands: Commands,
) {
    let key = &input.input;
    if key.state != ButtonState::Pressed || key.repeat {
        return;
    }
    let focused = input.focused_entity;
    match key.key_code {
        KeyCode::Escape if drag.keyboard => drag.cancel(),
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
            if drag.keyboard
                && let Some(item) = drag.item
            {
                if let Some(target) = find_up(focused, &parents, &targets) {
                    commands.trigger(CarbonItemDropped { target, item });
                }
                drag.cancel();
                input.propagate(false);
            } else if items.contains(focused) {
                *drag = CarbonItemDrag {
                    item: Some(focused),
                    keyboard: true,
                    ..default()
                };
                input.propagate(false);
            }
        }
        _ => {}
    }
}

/// Enter or Space on a focused button is consumed by the button, which
/// activates instead. A button that is a drop target (such as Drop) takes a
/// keyboard-held item that way. Global observers run before the button's own
/// `Activate` observer, which still sees the drag as active and can ignore
/// the press.
pub(crate) fn drop_on_activated_target(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    targets: Query<(), With<CarbonDropTarget>>,
    mut drag: ResMut<CarbonItemDrag>,
    mut commands: Commands,
) {
    if !drag.keyboard || drag.finished {
        return;
    }
    let Some(item) = drag.item else {
        return;
    };
    if let Some(target) = find_up(activate.entity, &parents, &targets) {
        commands.trigger(CarbonItemDropped { target, item });
        drag.finished = true;
    }
}

type DragItemParts = (
    Entity,
    &'static mut UiTransform,
    &'static mut Pickable,
    &'static InheritedVisibility,
    Has<Lifted>,
    Has<CarbonDragItem>,
);

/// Items, and what was one when it was lifted: a drop can leave its tile with
/// nothing to drag, and it still has to be put back.
type ItemOrLifted = Or<(With<CarbonDragItem>, With<Lifted>)>;

/// Moves the dragged item with the pointer, lifts it above the windows, and
/// borders the target it is over. Cancels a drag whose item has gone.
pub(crate) fn project_item_drag(
    mut drag: ResMut<CarbonItemDrag>,
    focus: Res<InputFocus>,
    theme: Res<CarbonTheme>,
    parents: Query<&ChildOf>,
    target_markers: Query<(), With<CarbonDropTarget>>,
    mut items: Query<DragItemParts, ItemOrLifted>,
    layout: Query<(&UiGlobalTransform, &ComputedNode)>,
    mut borders: Query<(Entity, &mut BorderColor), With<CarbonDropTarget>>,
    mut cursor: ResMut<OverrideCursor>,
    mut commands: Commands,
) {
    if drag.finished {
        drag.cancel();
    }
    if let Some(item) = drag.item
        && !items.get(item).is_ok_and(|parts| parts.5 && parts.3.get())
    {
        if drag.is_mouse_drag() {
            release_cursor(&mut cursor);
        }
        drag.cancel();
    }
    if drag.keyboard {
        let over = focus
            .get()
            .and_then(|focused| find_up(focused, &parents, &target_markers));
        if drag.over != over {
            drag.over = over;
        }
    }
    let mouse_drag = drag.is_mouse_drag();
    // How far the layout has moved the dragged item's parent since the drag
    // started; the item is shifted back by it to stay under the pointer.
    let mut layout_shift = Vec2::ZERO;
    if mouse_drag
        && let Some(position) = drag
            .item
            .and_then(|item| parents.get(item).ok())
            .and_then(|parent| layout.get(parent.parent()).ok())
            .map(|(global, node)| global.affine().translation * node.inverse_scale_factor())
    {
        let anchor = *drag.anchor.get_or_insert(position);
        layout_shift = position - anchor;
    }
    for (entity, mut transform, mut pickable, _, lifted, _) in &mut items {
        let active = drag.item == Some(entity);
        let translation = match (active, drag.keyboard) {
            (true, false) => {
                let offset = drag.offset - layout_shift;
                Val2::px(offset.x, offset.y)
            }
            (true, true) => Val2::px(0.0, KEYBOARD_LIFT),
            _ => Val2::ZERO,
        };
        if transform.translation != translation {
            transform.translation = translation;
        }
        let follows_pointer = active && mouse_drag;
        let wanted = if follows_pointer {
            Pickable::IGNORE
        } else {
            Pickable::default()
        };
        if pickable.should_block_lower != wanted.should_block_lower
            || pickable.is_hoverable != wanted.is_hoverable
        {
            *pickable = wanted;
        }
        if active && !lifted {
            commands
                .entity(entity)
                .insert((Lifted, GlobalZIndex(LIFTED_Z_INDEX), OverrideClip));
        } else if !active && lifted {
            commands
                .entity(entity)
                .remove::<(Lifted, GlobalZIndex, OverrideClip)>();
        }
    }
    for (entity, mut border) in &mut borders {
        let color = if drag.is_active() && drag.over == Some(entity) {
            theme.accent
        } else {
            Color::NONE
        };
        border.set_if_neq(BorderColor::all(color));
    }
}

/// The pointer moves in logical pixels, but UI units are scaled by
/// `UiScale`; dividing keeps the window under the pointer at any UI scale.
fn pointer_delta_in_ui_units(delta: Vec2, ui_scale: f32) -> Vec2 {
    if ui_scale > 0.0 && ui_scale.is_finite() {
        delta / ui_scale
    } else {
        delta
    }
}
