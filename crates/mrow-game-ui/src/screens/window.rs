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
            @dusk_land(Land::Menu)
            --
            @window(0, spec, contents)
            on(move |_close: On<WindowCloseRequested>, mut next: ResMut<NextState<AppState>>| {
                next.set(back);
            })
        ]
    }
}

/// The pictures of the land at dusk, by `tools/blender_backdrops.py`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Land {
    /// Behind the main menu and what docks over it, the car at the right.
    #[default]
    Menu,
    Loading,
    Adventure,
    Racing,
    Zen,
}

impl Land {
    const ALL: [Self; 5] = [
        Self::Menu,
        Self::Loading,
        Self::Adventure,
        Self::Racing,
        Self::Zen,
    ];

    const fn path(self) -> &'static str {
        match self {
            Self::Menu => "ui/backdrops/menu.webp",
            Self::Loading => "ui/backdrops/loading.webp",
            Self::Adventure => "ui/backdrops/adventure.webp",
            Self::Racing => "ui/backdrops/racing.webp",
            Self::Zen => "ui/backdrops/zen.webp",
        }
    }

    /// The point, as a share of the picture, that a crop keeps in place.
    const fn anchor(self) -> Vec2 {
        match self {
            Self::Menu => Vec2::new(1.0, 0.6),
            Self::Loading => Vec2::new(0.6, 0.6),
            _ => Vec2::new(0.5, 0.35),
        }
    }
}

/// Keeps the pictures loaded between screens, so none comes up without its own.
#[derive(Resource)]
pub(crate) struct HeldLand(
    #[expect(dead_code, reason = "only keeps them loaded")] Vec<Handle<Image>>,
);

pub(crate) fn hold_land(assets: Res<AssetServer>, mut commands: Commands) {
    let pictures = Land::ALL.map(|land| assets.load(land.path()));
    commands.insert_resource(HeldLand(pictures.into()));
}

/// A picture that fills its node. The caller gives the node its size.
pub(crate) fn land_picture(land: Land) -> impl Scene {
    bsn! {
        Pickable::IGNORE
        template(move |_| Ok(land))
        template(move |ctx| {
            let picture = ctx.resource::<AssetServer>().load(land.path());
            Ok(ImageNode::new(picture).with_mode(NodeImageMode::Stretch))
        })
    }
}

/// The land behind a whole screen.
pub(crate) fn dusk_land(land: Land) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().page)))
        @land_picture(land)
    }
}

/// Crops the pictures to the shape of their nodes, so none is stretched.
pub(crate) fn fit_land(
    images: Res<Assets<Image>>,
    mut pictures: Query<(&Land, &ComputedNode, &mut ImageNode)>,
) {
    for (land, node, mut picture) in &mut pictures {
        let Some(image) = images.get(&picture.image) else {
            continue;
        };
        let (whole, shown) = (image.size_f32(), node.size());
        if shown.min_element() <= 0.0 {
            continue;
        }
        let size = shown * (whole / shown).min_element();
        let corner = (whole - size) * land.anchor();
        let rect = Some(Rect::from_corners(corner, corner + size));
        if picture.rect != rect {
            picture.rect = rect;
        }
    }
}
