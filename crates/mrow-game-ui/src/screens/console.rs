//! BSN scene for the developer console window: the log of commands and
//! their results above a command field. Enter sends the line; Up and Down
//! bring back earlier ones. A Stop button shows while a line runs in the
//! background.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::FocusedInput,
    prelude::*,
    ui_widgets::Activate,
};
use mrow_ui::{
    CarbonButtonTone, CarbonTextChanged, CarbonTheme, KeepsArrows, WindowSize, WindowSpec,
    action_button, text_field,
};

use crate::console::{
    ConsoleField, ConsoleInput, ConsoleLogText, ConsoleStopButton, MAX_COMMAND_CHARS,
};
use mrow_gameplay::{console::ConsoleRequest, ui_stack::UiLayer};

use super::{gun_building::scrolling, window::game_window};

pub(crate) fn console_panel() -> impl Scene {
    let spec = WindowSpec::new("console.title", WindowSize::Dock).closable();
    bsn! {
        @game_window(35, UiLayer::Console, spec, bsn_list! {
            // As tall as `help`'s list, so the field stays in place.
            Node {
                width: percent(100),
                height: px(360),
                flex_shrink: 1.0,
                min_height: px(80),
                flex_direction: FlexDirection::Column,
            }
            Children [
                @scrolling(bsn_list! {
                    Text("")
                    ConsoleLogText
                    Node { width: percent(100), flex_shrink: 0.0 }
                    TextFont { font_size: px(13) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                })
            ]
            --
            @action_button("console.stop", CarbonButtonTone::Danger)
            ConsoleStopButton
            Node { display: Display::None, align_self: AlignSelf::FlexStart }
            on(|_activate: On<Activate>, mut request: ResMut<ConsoleRequest>| {
                request.0 = Some("stop".into());
            })
            --
            @text_field("console.placeholder", MAX_COMMAND_CHARS)
            ConsoleField
            // Up and Down bring back lines sent before.
            KeepsArrows
            Node { width: percent(100), min_width: px(240) }
            on(|change: On<CarbonTextChanged>, mut input: ResMut<ConsoleInput>| {
                input.text.clone_from(&change.value);
            })
            on(|mut key: On<FocusedInput<KeyboardInput>>,
                mut input: ResMut<ConsoleInput>,
                mut request: ResMut<ConsoleRequest>| {
                let event = &key.input;
                if event.key_code == KeyCode::Enter && event.state == ButtonState::Pressed && !event.repeat {
                    key.propagate(false);
                    request.0 = Some(input.send());
                }
            })
        })
    }
}
