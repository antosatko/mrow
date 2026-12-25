//! BSN scene for in-game UI: HUD, game menu, pause, settings, keybinds,
//! save and load windows, gun building, the shop, the journal, the developer
//! console, the end of the game, and toasts.

use bevy::{
    camera::Hdr, core_pipeline::tonemapping::Tonemapping, prelude::*, ui_widgets::Activate,
};
use mrow_ui::{CarbonButtonTone, WindowSize, WindowSpec, action_button, muted_text};

use mrow_core::state::AppState;
use mrow_gameplay::{
    ExitRequest, ExitTarget, GameMode, GameStartMode, SaveAction, SaveRequest, SaveSlot, SaveSlots,
    ui_stack::{UiLayer, UiStack},
};

use super::window::{game_window, when};

/// All in-game UI is declared as BSN scenes. Gameplay setup must not spawn UI.
pub(crate) fn spawn(world: &mut World) -> Result {
    let mode = *world.resource::<GameMode>();
    world.spawn_scene_list(scene(mode))?;
    Ok(())
}

/// The windows and the HUD `mode` has use for.
fn scene(mode: GameMode) -> impl SceneList {
    let saves = when(
        mode.saves(),
        bsn_list! { @super::saves::save_panel() -- @super::saves::load_panel() },
    );
    let refit = when(
        mode.refits(),
        bsn_list! { @super::gun_building::gun_building_panel(mode.has_weapons()) },
    );
    let shop = when(mode.has_trade(), bsn_list! { @super::shop::shop_panel() });
    let journal = when(
        mode.has_journal(),
        bsn_list! { @super::journal::journal_panel() },
    );
    let over = if mode.is_race() {
        when(true, bsn_list! { @super::races::result_screen() })
    } else {
        when(mode.takes_damage(), bsn_list! { @wreck_screen() })
    };
    bsn_list! {
        Camera2d
        // Draws over the 3D view without clearing it. Cameras sharing a
        // window must agree on MSAA and HDR, or each gets its own image and
        // this one hides the 3D view: the 3D camera has MSAA off (for SSAO
        // and TAA) and HDR on (for the sky). The 3D image is tonemapped
        // already, so this camera does not tonemap again.
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
        }
        Msaa::Off
        Hdr
        Tonemapping::None
        IsDefaultUiCamera
        DespawnOnExit::<AppState>(AppState::InGame)
        --
        @super::hud::hud(mode)
        --
        @super::settings::settings_panel()
        --
        @super::keybinds::keybinds_panel()
        --
        {saves}
        --
        {refit}
        --
        {shop}
        --
        @super::forecast::forecast_panel()
        --
        {journal}
        --
        @super::console::console_panel()
        --
        @game_menu_modal(mode)
        --
        @pause_overlay()
        --
        {over}
        --
        @super::notifications::notifications()
    }
}

fn game_menu_modal(mode: GameMode) -> impl Scene {
    let saves = when(
        mode.saves(),
        bsn_list! {
            @open_button("game_menu.save", UiLayer::SaveGame)
            --
            @open_button("game_menu.load", UiLayer::LoadGame)
        },
    );
    let journal = when(
        mode.has_journal(),
        bsn_list! { @open_button("game_menu.journal", UiLayer::Journal) },
    );
    let race = when(
        mode.is_race(),
        bsn_list! {
            @action_button("race.restart", CarbonButtonTone::Secondary)
            on(super::races::race_again)
            --
            @game_menu_action("race.choose", GameMenuAction::ExitToRaces, CarbonButtonTone::Secondary)
        },
    );
    let spec = WindowSpec::new("game_menu.title", WindowSize::Compact)
        .with_help("game_menu.title", "game_menu.help")
        .closable();
    bsn! {
        @game_window(30, UiLayer::GameMenu, spec, bsn_list! {
            @game_menu_action("game_menu.continue", GameMenuAction::Continue, CarbonButtonTone::Primary)
            --
            {race}
            --
            {journal}
            --
            {saves}
            --
            @open_button("game_menu.settings", UiLayer::Settings)
            --
            @game_menu_action("game_menu.exit_main", GameMenuAction::ExitToMain, CarbonButtonTone::Secondary)
            --
            @game_menu_action("game_menu.exit_desktop", GameMenuAction::ExitToDesktop, CarbonButtonTone::Danger)
        })
    }
}

/// Opens another window over the menu.
fn open_button(label: &'static str, layer: UiLayer) -> impl Scene {
    bsn! {
        @action_button(label, CarbonButtonTone::Secondary)
        on(move |_activate: On<Activate>, mut ui: ResMut<UiStack>| { ui.push(layer); })
    }
}

#[derive(Clone, Copy)]
enum GameMenuAction {
    Continue,
    ExitToRaces,
    ExitToMain,
    ExitToDesktop,
}

fn game_menu_action(
    label: &'static str,
    action: GameMenuAction,
    tone: CarbonButtonTone,
) -> impl Scene {
    bsn! {
        @action_button(label, tone)
        on(move |_activate: On<Activate>,
            mut ui: ResMut<UiStack>,
            mut exit: ResMut<ExitRequest>| {
            ui.remove(UiLayer::GameMenu);
            // Gameplay carries the exit out, and saves first if the mode has
            // saves.
            exit.0 = match action {
                GameMenuAction::Continue => None,
                GameMenuAction::ExitToRaces => Some(ExitTarget::Races),
                GameMenuAction::ExitToMain => Some(ExitTarget::MainMenu),
                GameMenuAction::ExitToDesktop => Some(ExitTarget::Desktop),
            };
        })

    }
}

fn pause_overlay() -> impl Scene {
    let spec = WindowSpec::new("pause.title", WindowSize::Compact)
        .with_help("pause.title", "pause.help")
        .closable();
    bsn! {
        @game_window(25, UiLayer::Pause, spec, bsn_list! {
            @action_button("pause.open_menu", CarbonButtonTone::Secondary)
            on(|_activate: On<Activate>, mut ui: ResMut<UiStack>| {
                ui.push(UiLayer::GameMenu);
            })
        })
    }
}

/// The game-over screen after the car is wrecked. It has no Close: the
/// player tries again, starts a new drive, or leaves.
fn wreck_screen() -> impl Scene {
    let spec = WindowSpec::new("wrecked.title", WindowSize::Compact);
    bsn! {
        @game_window(40, UiLayer::Wrecked, spec, bsn_list! {
            @muted_text("wrecked.body", 14.0)
            --
            @action_button("wrecked.try_again", CarbonButtonTone::Primary)
            on(try_again)
            --
            @action_button("wrecked.new_drive", CarbonButtonTone::Secondary)
            on(|_activate: On<Activate>, mut exit: ResMut<ExitRequest>| {
                exit.0 = Some(ExitTarget::Garage);
            })
            --
            @action_button("wrecked.main_menu", CarbonButtonTone::Secondary)
            on(|_activate: On<Activate>, mut exit: ResMut<ExitRequest>| {
                exit.0 = Some(ExitTarget::MainMenu);
            })
        })
    }
}

/// Loads the most recent save, or restarts with the same car if there is
/// none. A wreck is never saved, so this always gives a drivable car.
fn try_again(
    _activate: On<Activate>,
    slots: Res<SaveSlots>,
    mut save_request: ResMut<SaveRequest>,
    mut start_mode: ResMut<GameStartMode>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let latest = SaveSlot::all()
        .filter_map(|slot| slots.get(slot).map(|summary| (slot, summary.saved_at)))
        .max_by_key(|(_, saved_at)| *saved_at)
        .map(|(slot, _)| slot);
    match latest {
        Some(slot) => save_request.0 = Some(SaveAction::Load(slot)),
        None => {
            *start_mode = GameStartMode::NewGame;
            next_state.set(AppState::Loading);
        }
    }
}
