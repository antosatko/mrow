//! The call at the top of the HUD: a picture and a word when danger comes or a
//! big fight starts. Its ViewModel and projection.

use bevy::prelude::*;
use mrow_gameplay::{
    bosses::{Boss, BossFight},
    notifications::GameNotice,
};
use mrow_ui::{CarbonStrings, show_node};

use crate::hud_look::{HudIcon, INK, show_icon};

/// Seconds a call stays.
const TIME: f32 = 2.6;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CallPart {
    #[default]
    Banner,
    Icon,
    Word,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct CallViewModel(Option<(HudIcon, String)>);

fn call(notice: &GameNotice) -> Option<(HudIcon, &'static str)> {
    Some(match notice {
        GameNotice::CargoAmbush | GameNotice::Piece { .. } | GameNotice::Transmitter => {
            (HudIcon::Raider, "notice.call.ambush")
        }
        GameNotice::Besieged => (HudIcon::Siege, "notice.call.siege"),
        GameNotice::TownLost => (HudIcon::Siege, "notice.call.town_lost"),
        GameNotice::Answered => (HudIcon::Helicopter, "notice.call.gunship"),
        _ => return None,
    })
}

pub(crate) fn sync_call_view_model(
    time: Res<Time>,
    fight: Res<BossFight>,
    strings: Res<CarbonStrings>,
    mut notices: MessageReader<GameNotice>,
    mut boss: Local<Option<Boss>>,
    mut left: Local<f32>,
    mut view_model: ResMut<CallViewModel>,
) {
    *left -= time.delta_secs();
    let mut next = notices.read().filter_map(call).last();
    let fought = fight.0.map(|(boss, _)| boss);
    if *boss != fought {
        *boss = fought;
        if let Some(boss) = fought {
            let name = match boss {
                Boss::Wrecks => "boss.wrecks",
                Boss::Legion => "boss.legion",
                Boss::Helicopter => "boss.helicopter",
                Boss::Ghost => "boss.ghost",
            };
            next = Some((HudIcon::from(boss), name));
        }
    }
    if let Some((icon, key)) = next {
        *left = TIME;
        view_model.set_if_neq(CallViewModel(Some((icon, strings.text(key)))));
    } else if *left <= 0.0 {
        view_model.set_if_neq(CallViewModel(None));
    }
}

pub(crate) fn call_projection(
    view_model: Res<CallViewModel>,
    added: Query<(), Added<CallPart>>,
    mut parts: Query<(
        &CallPart,
        &mut Node,
        Option<&mut Text>,
        Option<&mut ImageNode>,
    )>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (part, mut node, text, image) in &mut parts {
        if *part == CallPart::Banner {
            show_node(&mut node, view_model.0.is_some());
        }
        let Some((icon, word)) = &view_model.0 else {
            continue;
        };
        if let Some(mut image) = image {
            show_icon(&mut image, *icon, INK);
        }
        if let Some(mut text) = text
            && text.0 != *word
        {
            text.0.clone_from(word);
        }
    }
}
