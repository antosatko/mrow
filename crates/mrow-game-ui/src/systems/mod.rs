//! UI state-to-view systems: input handling and projection.

mod input;
mod projection;

pub(super) use input::{
    go_back_from_app_screen, handle_ui_input, open_wreck_screen, pause_on_focus_loss,
};
pub(super) use projection::{
    apply_ui_scale, cursor_projection, overlay_visibility_projection, player_settings_projection,
};
