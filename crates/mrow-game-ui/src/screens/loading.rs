//! BSN scene for the loading screen: what is being built, a bar with how far
//! it has come, and a tip that changes now and then.

use bevy::prelude::*;
use mrow_ui::{CarbonText, CarbonTheme};
use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hash, Hasher},
    time::{SystemTime, UNIX_EPOCH},
};

use mrow_core::state::AppState;
use mrow_gameplay::loading::{LoadingProgress, LoadingStep};

/// Strings keys of the tips, shown in turn from a random one.
const TIPS: [&str; 8] = [
    "loading.tip_1",
    "loading.tip_2",
    "loading.tip_3",
    "loading.tip_4",
    "loading.tip_5",
    "loading.tip_6",
    "loading.tip_7",
    "loading.tip_8",
];
/// Seconds each tip stays.
const TIP_TIME: f32 = 6.0;
/// How quickly the bar catches up with the real progress, per second.
const CATCH_UP: f32 = 8.0;

/// What the loading screen shows.
#[derive(Resource, Debug, Default)]
pub(crate) struct LoadingViewModel {
    step: LoadingStep,
    /// Length of the bar, from 0 to 1, easing toward the real progress.
    shown: f32,
    tip: usize,
    tip_age: f32,
}

/// A part of the loading screen that changes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LoadingPart {
    #[default]
    Step,
    Percent,
    Fill,
    Tip,
}

const fn step_label(step: LoadingStep) -> &'static str {
    match step {
        LoadingStep::Course => "loading.course",
        LoadingStep::Rivers => "loading.rivers",
        LoadingStep::Places => "loading.places",
        LoadingStep::Roads => "loading.roads",
        LoadingStep::Land => "loading.land",
        LoadingStep::View => "loading.view",
    }
}

/// Shown while gameplay generates the terrain around the start.
pub(crate) fn scene() -> impl SceneList {
    bsn_list! {
        Camera2d
        Camera {
            order: 10,
        }
        IsDefaultUiCamera
        DespawnOnExit::<AppState>(AppState::Loading)
        --
        @loading_content()
    }
}

fn loading_content() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            height: percent(100),
            min_width: px(0),
            min_height: px(0),
            padding: UiRect::axes(px(20), px(24)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().page)))
        DespawnOnExit::<AppState>(AppState::Loading)
        Children [
            Node {
                width: percent(100),
                max_width: px(460),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
            }
            Children [
                Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Baseline,
                    column_gap: px(16),
                }
                Children [
                    Text("")
                    CarbonText("loading.rivers")
                    LoadingPart::Step
                    TextFont { font_size: px(22) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                    --
                    Text("")
                    LoadingPart::Percent
                    TextFont { font_size: px(15) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                ]
                --
                Node {
                    width: percent(100),
                    height: px(8),
                    border_radius: BorderRadius::all(px(4)),
                    overflow: Overflow::clip(),
                }
                template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_raised)))
                Children [
                    Node {
                        width: percent(0),
                        height: percent(100),
                        border_radius: BorderRadius::all(px(4)),
                    }
                    LoadingPart::Fill
                    template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().accent)))
                ]
                --
                // Room for two lines, so the rest does not move with the tip.
                Node { width: percent(100), min_height: px(44), margin: UiRect::top(px(8)) }
                Children [
                    Text("")
                    CarbonText("loading.tip_1")
                    LoadingPart::Tip
                    Node { width: percent(100) }
                    TextFont { font_size: px(14) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                ]
            ]
        ]
    }
}

pub(crate) fn reset_loading_view_model(mut view_model: ResMut<LoadingViewModel>) {
    *view_model = LoadingViewModel {
        tip: random_tip(),
        ..default()
    };
}

pub(crate) fn sync_loading_view_model(
    time: Res<Time<Real>>,
    progress: Res<LoadingProgress>,
    mut view_model: ResMut<LoadingViewModel>,
) {
    let dt = time.delta_secs();
    view_model.step = progress.step;
    view_model.shown += (progress.fraction - view_model.shown) * (1.0 - (-CATCH_UP * dt).exp());
    view_model.tip_age += dt;
    if view_model.tip_age > TIP_TIME {
        view_model.tip_age = 0.0;
        view_model.tip = (view_model.tip + 1) % TIPS.len();
    }
}

pub(crate) fn loading_projection(
    view_model: Res<LoadingViewModel>,
    mut labels: Query<(&LoadingPart, &mut CarbonText)>,
    mut texts: Query<(&LoadingPart, &mut Text), Without<CarbonText>>,
    mut nodes: Query<(&LoadingPart, &mut Node)>,
) {
    for (part, mut label) in &mut labels {
        let key = match part {
            LoadingPart::Step => step_label(view_model.step),
            LoadingPart::Tip => TIPS[view_model.tip],
            _ => continue,
        };
        if label.0 != key {
            label.0 = key;
        }
    }
    let whole = (view_model.shown * 100.0).round();
    for (part, mut text) in &mut texts {
        if *part == LoadingPart::Percent {
            text.set_if_neq(Text(format!("{whole:.0}%")));
        }
    }
    for (part, mut node) in &mut nodes {
        let width = percent(view_model.shown * 100.0);
        if *part == LoadingPart::Fill && node.width != width {
            node.width = width;
        }
    }
}

fn random_tip() -> usize {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();

    let mut hasher = RandomState::new().build_hasher();
    time.as_nanos().hash(&mut hasher);

    hasher.finish() as usize % TIPS.len()
}
