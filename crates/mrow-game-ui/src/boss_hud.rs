//! The bar at the top of the HUD that says how much is left of the big fight's
//! boss: its ViewModel and projection. `calls.rs` calls out the name.

use bevy::prelude::*;
use mrow_gameplay::bosses::{Boss, BossFight};
use mrow_ui::show_node;

use crate::hud_look::{HudIcon, INK, IconParts, show_icon};

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BossPart {
    #[default]
    Bar,
    Icon,
    Fill,
}

#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub(crate) struct BossHudViewModel {
    /// Who, and the health left in tenths of a percent.
    fight: Option<(Boss, u16)>,
}

pub(crate) fn sync_boss_hud_view_model(
    fight: Res<BossFight>,
    mut view_model: ResMut<BossHudViewModel>,
) {
    let fight =
        (fight.0).map(|(boss, share)| (boss, (share.clamp(0.0, 1.0) * 1000.0).ceil() as u16));
    view_model.set_if_neq(BossHudViewModel { fight });
}

pub(crate) fn boss_hud_projection(
    view_model: Res<BossHudViewModel>,
    added: Query<(), Added<BossPart>>,
    mut parts: Query<(&BossPart, &mut Node, Option<IconParts>)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (part, mut node, image) in &mut parts {
        if *part == BossPart::Bar {
            show_node(&mut node, view_model.fight.is_some());
        }
        let Some((boss, left)) = view_model.fight else {
            continue;
        };
        match part {
            BossPart::Bar => {}
            BossPart::Icon => {
                if let Some(mut image) = image {
                    show_icon(&mut image, HudIcon::from(boss), INK);
                }
            }
            BossPart::Fill => node.width = percent(f32::from(left) / 10.0),
        }
    }
}
