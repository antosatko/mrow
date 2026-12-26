//! BSN scene for the toast notification slots.

use bevy::{picking::events::PointerClick, prelude::*};
use mrow_ui::{CarbonRichText, CarbonTextTone, notification_stack, notification_toast, rich_text};

use crate::{
    components::ToastRoot,
    notifications::{
        NOTIFICATION_SLOTS, NOTIFICATION_WORD_SLOTS, NotificationSlot, NotificationText,
        NotificationViewModel,
    },
};
use mrow_core::state::AppState;

/// Fixed toast slots in the bottom-right corner, above the speedometer and
/// every other overlay. Clicking a toast dismisses it.
pub(crate) fn notifications() -> impl Scene {
    let slots: Vec<_> = (0..NOTIFICATION_SLOTS)
        .map(|slot| {
            bsn! {
                @notification_toast(bsn! {
                    @rich_text(NOTIFICATION_WORD_SLOTS, 13.0, CarbonTextTone::Ink, CarbonRichText::default())
                    NotificationText(slot)
                })
                NotificationSlot(slot)
                on(move |_click: On<PointerClick>, mut view_model: ResMut<NotificationViewModel>| {
                    view_model.dismiss(slot);
                })
            }
        })
        .collect();
    bsn! {
        // Clears the speedometer in the same corner.
        @notification_stack(50, px(200), slots)
        ToastRoot
        DespawnOnExit::<AppState>(AppState::InGame)
    }
}
