//! Presentation-only window dragging. A pointer drag that starts on a
//! `CarbonDragHandle` (outside any button) moves the nearest `CarbonDraggable`
//! ancestor. The observer only records the offset; `keep_draggables_in_view`
//! clamps it every frame so the grab area can never leave the screen (this also
//! snaps a window back when it is reopened or the game window shrinks), and
//! `apply_drag_offsets` projects it into `UiTransform`.

use bevy::{
    picking::{
        cursor::{EntityCursor, OverrideCursor},
        events::{PointerDrag, PointerDragEnd, PointerDragStart},
        pointer::PointerButton,
    },
    prelude::*,
    ui::UiTransform,
    ui_widgets::Button,
    window::SystemCursorIcon,
};

/// Height of the strip at the top of a draggable node that must stay on
/// screen. It covers a window's padding and title bar, so the title bar can
/// always be grabbed again.
const VISIBLE_TOP_BAND: f32 = 56.0;
/// Horizontal extent of a draggable node that must stay on screen.
const VISIBLE_WIDTH: f32 = 160.0;

/// A node that can be moved by dragging one of its `CarbonDragHandle`
/// descendants. `offset` is in UI units (logical pixels at a `UiScale` of 1)
/// from the node's laid-out position, which is centred in its parent.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct CarbonDraggable {
    pub offset: Vec2,
}

/// The grab area that moves the nearest `CarbonDraggable` ancestor. It shows
/// the grab cursor, and the grabbing cursor while a drag is in progress.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(EntityCursor = EntityCursor::System(SystemCursorIcon::Grab))]
pub struct CarbonDragHandle;

/// Shows the grabbing cursor everywhere while a window is dragged, so it does
/// not flicker when the pointer outruns the title bar.
pub(crate) fn start_drag_cursor(
    drag: On<PointerDragStart>,
    handles: Query<(), With<CarbonDragHandle>>,
    buttons: Query<(), With<Button>>,
    parents: Query<&ChildOf>,
    mut cursor: ResMut<OverrideCursor>,
) {
    if drag.button != PointerButton::Primary || buttons.contains(drag.entity) {
        return;
    }
    let on_handle = std::iter::once(drag.entity)
        .chain(parents.iter_ancestors(drag.entity))
        .take_while(|entity| !buttons.contains(*entity))
        .any(|entity| handles.contains(entity));
    if on_handle && drag.entity == drag.original_event_target() {
        cursor.0 = Some(EntityCursor::System(SystemCursorIcon::Grabbing));
    }
}

/// Restores hover-driven cursors when a window drag ends.
pub(crate) fn end_drag_cursor(drag: On<PointerDragEnd>, mut cursor: ResMut<OverrideCursor>) {
    if drag.entity == drag.original_event_target()
        && cursor.0 == Some(EntityCursor::System(SystemCursorIcon::Grabbing))
    {
        cursor.0 = None;
    }
}

pub(crate) fn drag_windows(
    mut drag: On<PointerDrag>,
    handles: Query<(), With<CarbonDragHandle>>,
    buttons: Query<(), With<Button>>,
    parents: Query<&ChildOf>,
    mut draggables: Query<&mut CarbonDraggable>,
    ui_scale: Res<UiScale>,
) {
    let handle = drag.entity;
    if drag.button != PointerButton::Primary || !handles.contains(handle) {
        return;
    }
    drag.propagate(false);

    // Dragging that starts on a control inside the handle (such as Close)
    // belongs to that control.
    let mut current = drag.original_event_target();
    while current != handle {
        if buttons.contains(current) {
            return;
        }
        let Ok(parent) = parents.get(current) else {
            break;
        };
        current = parent.parent();
    }

    let mut current = handle;
    let window = loop {
        let Ok(parent) = parents.get(current) else {
            return;
        };
        current = parent.parent();
        if draggables.contains(current) {
            break current;
        }
    };

    if let Ok(mut draggable) = draggables.get_mut(window) {
        draggable.offset += pointer_delta_in_ui_units(drag.delta, ui_scale.0);
    }
}

/// The pointer moves in logical pixels, but UI units are scaled by
/// `UiScale`; dividing keeps the window under the pointer at any UI scale.
pub(crate) fn pointer_delta_in_ui_units(delta: Vec2, ui_scale: f32) -> Vec2 {
    if ui_scale > 0.0 && ui_scale.is_finite() {
        delta / ui_scale
    } else {
        delta
    }
}

/// Clamps every draggable's offset so its top band stays inside its parent.
/// Runs each frame, so hidden windows are corrected before they are shown.
pub(crate) fn keep_draggables_in_view(
    mut draggables: Query<(&mut CarbonDraggable, &ComputedNode, &ChildOf)>,
    nodes: Query<&ComputedNode>,
) {
    for (mut draggable, node, parent) in &mut draggables {
        let Ok(container) = nodes.get(parent.parent()) else {
            continue;
        };
        let size = node.size() * node.inverse_scale_factor();
        let container = container.size() * container.inverse_scale_factor();
        if size == Vec2::ZERO || container == Vec2::ZERO {
            continue;
        }
        let clamped = clamp_offset(draggable.offset, size, container);
        if clamped != draggable.offset {
            draggable.offset = clamped;
        }
    }
}

/// Offset range that keeps the top band of a `size` node, centred in
/// `container`, fully on screen and at least `VISIBLE_WIDTH` of it visible
/// horizontally.
fn clamp_offset(offset: Vec2, size: Vec2, container: Vec2) -> Vec2 {
    let half_gap = (container - size) * 0.5;
    let visible_width = VISIBLE_WIDTH.min(size.x);
    let band = VISIBLE_TOP_BAND.min(size.y);
    // The node's left edge sits at half_gap.x + offset.x.
    let min_x = visible_width - size.x - half_gap.x;
    let max_x = container.x - visible_width - half_gap.x;
    // The node's top edge sits at half_gap.y + offset.y.
    let min_y = -half_gap.y;
    let max_y = container.y - band - half_gap.y;
    Vec2::new(
        offset.x.clamp(min_x.min(max_x), max_x.max(min_x)),
        offset.y.clamp(min_y.min(max_y), max_y.max(min_y)),
    )
}

pub(crate) fn apply_drag_offsets(
    mut windows: Query<(&CarbonDraggable, &mut UiTransform), Changed<CarbonDraggable>>,
) {
    for (draggable, mut transform) in &mut windows {
        transform.translation = Val2::px(draggable.offset.x, draggable.offset.y);
    }
}
