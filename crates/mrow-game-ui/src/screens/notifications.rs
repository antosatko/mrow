//! BSN scene for the toast notification slots.

use bevy::{
    picking::{cursor::EntityCursor, events::PointerClick, hover::Hovered},
    prelude::*,
    ui::RelativeCursorPosition,
    window::SystemCursorIcon,
};
use mrow_ui::{CarbonRichText, CarbonTextTone, notification_stack, rich_text};

use crate::{
    components::ToastRoot,
    hud_look::{HudFont, HudIcon, INK, fade_right, hud_icon},
    notifications::{
        NOTIFICATION_SLOTS, NOTIFICATION_WORD_SLOTS, NotificationIcon, NotificationSlot,
        NotificationText, NotificationViewModel,
    },
};
use mrow_core::state::AppState;

/// Fixed toast slots at the right edge, above the scrap and every other
/// overlay. Clicking a toast dismisses it.
pub(crate) fn notifications() -> impl Scene {
    let slots: Vec<_> = (0..NOTIFICATION_SLOTS)
        .map(|slot| {
            bsn! {
                @toast(slot)
                on(move |_click: On<PointerClick>, mut view_model: ResMut<NotificationViewModel>| {
                    view_model.dismiss(slot);
                })
            }
        })
        .collect();
    bsn! {
        @notification_stack(50, px(48), slots)
        Node { right: px(0) }
        ToastRoot
        DespawnOnExit::<AppState>(AppState::InGame)
    }
}

/// A line of text and its picture, on a shade that fades to the left.
fn toast(slot: usize) -> impl Scene {
    bsn! {
        Node {
            align_self: AlignSelf::FlexEnd,
            max_width: percent(100),
            min_height: px(30),
            padding: UiRect { left: px(48), right: px(14), top: px(3), bottom: px(3) },
            align_items: AlignItems::Center,
            column_gap: px(10),
        }
        NotificationSlot(slot)
        HudFont
        EntityCursor::System(SystemCursorIcon::Pointer)
        Hovered(false)
        RelativeCursorPosition
        Visibility::Hidden
        template(|_| Ok(fade_right()))
        Children [
            @rich_text(NOTIFICATION_WORD_SLOTS, 14.0, CarbonTextTone::Ink, CarbonRichText::default())
            NotificationText(slot)
            Pickable::IGNORE
            --
            @hud_icon(HudIcon::Done, 24.0, INK)
            NotificationIcon(slot)
        ]
    }
}
