//! The bar at the top of the HUD that says who the big fight is with and how
//! much of them is left: its ViewModel and projection.

use bevy::prelude::*;
use mrow_gameplay::bosses::BossFight;
use mrow_ui::{CarbonStrings, CarbonTheme};

/// The bar's root, its name, and the filled part.
#[derive(Component, Clone, Copy, Default)]
pub(crate) struct BossBar;

#[derive(Component, Clone, Copy, Default)]
pub(crate) struct BossName;

#[derive(Component, Clone, Copy, Default)]
pub(crate) struct BossFill;

#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub(crate) struct BossHudViewModel {
    /// Empty without a fight.
    name: String,
    /// Health left, in tenths of a percent.
    left: u16,
}

pub(crate) fn sync_boss_hud_view_model(
    fight: Res<BossFight>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<BossHudViewModel>,
) {
    let next = fight
        .0
        .map_or_else(BossHudViewModel::default, |(boss, share)| {
            BossHudViewModel {
                name: strings.text(&format!("boss.{}", boss.key())),
                left: (share.clamp(0.0, 1.0) * 1000.0).ceil() as u16,
            }
        });
    view_model.set_if_neq(next);
}

pub(crate) fn boss_hud_projection(
    view_model: Res<BossHudViewModel>,
    theme: Res<CarbonTheme>,
    added: Query<(), Added<BossBar>>,
    mut bars: Query<&mut Node, (With<BossBar>, Without<BossFill>)>,
    mut names: Query<&mut Text, With<BossName>>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), (With<BossFill>, Without<BossBar>)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for mut node in &mut bars {
        node.display = if view_model.name.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
    }
    for mut text in &mut names {
        if text.0 != view_model.name {
            text.0.clone_from(&view_model.name);
        }
    }
    for (mut node, mut color) in &mut fills {
        node.width = percent(f32::from(view_model.left) / 10.0);
        color.set_if_neq(BackgroundColor(theme.danger));
    }
}
