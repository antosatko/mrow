//! Owners for the Carbon `window`. `game_window` adds what Carbon cannot know
//! about in-game windows: despawning with `AppState::InGame`, showing exactly
//! while its `UiLayer` is on the UiStack (via `OverlayRoot`), and answering
//! Close by removing that layer. `app_window` does the same for screens
//! outside gameplay.

use bevy::prelude::*;
use mrow_ui::{CarbonTheme, WindowCloseRequested, WindowSpec, window};

use crate::components::OverlayRoot;
use mrow_core::state::AppState;
use mrow_gameplay::ui_stack::{UiLayer, UiStack};

pub(crate) fn game_window(
    z_index: i32,
    layer: UiLayer,
    spec: WindowSpec,
    contents: impl SceneList,
) -> impl Scene {
    bsn! {
        @window(z_index, spec, contents)
        OverlayRoot(layer)
        Visibility::Hidden
        DespawnOnExit::<AppState>(AppState::InGame)
        on(move |_close: On<WindowCloseRequested>, mut ui: ResMut<UiStack>| {
            ui.remove(layer);
        })
    }
}

/// `contents` if they are wanted, else nothing, for parts of a screen only
/// some game modes have.
pub(crate) fn when(wanted: bool, contents: impl SceneList) -> Box<dyn SceneList> {
    if wanted {
        Box::new(contents)
    } else {
        Box::new(Vec::<Box<dyn Scene>>::new())
    }
}

/// Carbon window for an application screen outside gameplay (main menu,
/// settings, credits). It sits on the land at dusk, lives while `state` is
/// active, and answers Close by returning to `back`.
pub(crate) fn app_window(
    state: AppState,
    back: AppState,
    spec: WindowSpec,
    contents: impl SceneList,
) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            height: percent(100),
        }
        DespawnOnExit::<AppState>(state)
        Children [
            @dusk_land()
            --
            @window(0, spec, contents)
            on(move |_close: On<WindowCloseRequested>, mut next: ResMut<NextState<AppState>>| {
                next.set(back);
            })
        ]
    }
}

const LAND: &str = "ui/backdrops/dusk.png";

/// Keeps the picture loaded between screens, so none comes up without it.
#[derive(Resource)]
pub(crate) struct HeldLand(#[expect(dead_code, reason = "only keeps it loaded")] Handle<Image>);

pub(crate) fn hold_land(assets: Res<AssetServer>, mut commands: Commands) {
    commands.insert_resource(HeldLand(assets.load(LAND)));
}

/// A part of the picture of the land, from its pixels.
pub(crate) fn land_part(part: Rect) -> impl Scene {
    bsn! {
        Pickable::IGNORE
        template(move |ctx| {
            let picture = ctx.resource::<AssetServer>().load(LAND);
            Ok(ImageNode::new(picture)
                .with_rect(part)
                .with_mode(NodeImageMode::Stretch))
        })
    }
}

/// The hills after sunset, behind every screen outside the drive.
pub(crate) fn dusk_land() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
        }
        Pickable::IGNORE
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().page)))
        template(|ctx| {
            let picture = ctx.resource::<AssetServer>().load(LAND);
            Ok(ImageNode::new(picture).with_mode(NodeImageMode::Stretch))
        })
    }
}
