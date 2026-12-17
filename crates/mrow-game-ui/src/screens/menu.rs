//! BSN scene for the main menu.

use bevy::{prelude::*, ui_widgets::Activate};
use mrow_ui::{CarbonButtonTone, WindowSize, WindowSpec, action_button};

use mrow_core::{state::AppState, storage::Storage};
use mrow_gameplay::{GameStartMode, SaveSlot, has_saved_game};

use super::window::app_window;

/// Spawns the main menu. Continue is offered only when there is a save to
/// continue from, so the scene is built from that.
pub(crate) fn spawn(world: &mut World) -> Result {
    let can_continue = has_saved_game(world.resource::<Storage>());
    world.spawn_scene_list(scene(can_continue))?;
    Ok(())
}

fn scene(can_continue: bool) -> impl SceneList {
    bsn_list! {
        Camera2d
        DespawnOnExit::<AppState>(AppState::MainMenu)
        --
        @main_menu(can_continue)
    }
}

/// The main menu. The way into the game is the one filled (primary) button
/// and comes first, so it also gets keyboard focus: Continue when there is a
/// save, otherwise Play.
fn main_menu(can_continue: bool) -> impl Scene {
    let spec = WindowSpec::new("menu.title", WindowSize::Compact);
    let (continue_button, play_tone): (Vec<Box<dyn Scene>>, _) = if can_continue {
        (
            vec![Box::new(continue_button())],
            CarbonButtonTone::Secondary,
        )
    } else {
        (Vec::new(), CarbonButtonTone::Primary)
    };
    bsn! {
        @app_window(AppState::MainMenu, AppState::MainMenu, spec, bsn_list! {
            Node { width: percent(100), flex_direction: FlexDirection::Column }
            Children [ {continue_button} ]
            --
            @menu_button("menu.play", play_tone, AppState::ModeSelect)
            --
            @menu_button("menu.load_save", CarbonButtonTone::Secondary, AppState::Load)
            --
            @menu_button("menu.settings", CarbonButtonTone::Secondary, AppState::Settings)
            --
            @menu_button("menu.credits", CarbonButtonTone::Secondary, AppState::Credits)
            --
            @exit_button()
        })
    }
}

fn continue_button() -> impl Scene {
    bsn! {
        @action_button("menu.continue", CarbonButtonTone::Primary)
        on(|_activate: On<Activate>,
            mut start_mode: ResMut<GameStartMode>,
            mut next_state: ResMut<NextState<AppState>>| {
            *start_mode = GameStartMode::Load(SaveSlot::Autosave);
            next_state.set(AppState::Loading);
        })
    }
}

fn menu_button(label: &'static str, tone: CarbonButtonTone, target: AppState) -> impl Scene {
    bsn! {
        @action_button(label, tone)
        on(move |_activate: On<Activate>, mut next_state: ResMut<NextState<AppState>>| {
            info!("Transition: Moving to {:?}", target);
            next_state.set(target);
        })
    }
}

fn exit_button() -> impl Scene {
    bsn! {
        @action_button("menu.exit", CarbonButtonTone::Secondary)
        on(|_activate: On<Activate>, mut app_exit: MessageWriter<AppExit>| {
            app_exit.write(AppExit::Success);
        })
    }
}
