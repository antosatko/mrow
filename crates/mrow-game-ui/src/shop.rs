//! The shop window's ViewModel, buy buttons and projection: what the farm
//! or town the car is in sells. Buying asks gameplay through `BuyRequests`.
//! The scene lives in `screens/shop.rs`.

use bevy::{prelude::*, ui::InteractionDisabled, ui_widgets::Activate};
use mrow_ui::{CarbonInline, CarbonStrings};

use crate::{
    garage::turret_label,
    gun_building::{fits_line, upgrade_name, utility_name},
    strings::number,
};
use mrow_gameplay::{
    shops::{BuyRequests, NearbyPlace, Scrap, SoldWares, Ware},
    terrain::{SiteKind, Trade},
    utilities::{Activation, Utilities, Utility, UtilitySlot},
    weapons::{Armory, Loadout},
};

#[derive(Clone, Debug, PartialEq)]
struct ShopRow {
    name: String,
    /// What kind of thing it is and where it goes.
    kind: String,
    description: String,
    button: String,
    can_buy: bool,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct ShopViewModel {
    place: String,
    scrap: String,
    rows: Vec<ShopRow>,
}

/// Text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ShopText {
    #[default]
    Place,
    Scrap,
    Name(usize),
    Kind(usize),
    Description(usize),
    Button(usize),
}

/// A row, hidden past the end of the stock.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ShopRowNode(pub usize);

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct BuyButton(pub usize);

/// Where a utility goes and how it is worked, as in "Back · hold G".
pub(crate) fn utility_kind(strings: &CarbonStrings, utility: Utility) -> String {
    let (slot, hold, press) = match utility.slot() {
        UtilitySlot::Front => (
            "utility_kind.front",
            "utility_kind.hold_front",
            "utility_kind.press_front",
        ),
        UtilitySlot::Back => (
            "utility_kind.back",
            "utility_kind.hold_back",
            "utility_kind.press_back",
        ),
    };
    let how = match utility.activation() {
        Activation::Passive => "utility_kind.passive",
        Activation::Hold | Activation::Burn { .. } => hold,
        Activation::Toggle | Activation::Press { .. } | Activation::Timed { .. } => press,
    };
    format!("{} · {}", strings.text(slot), strings.plain(how, &[]))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_shop_view_model(
    nearby: Res<NearbyPlace>,
    sold: Res<SoldWares>,
    scrap: Res<Scrap>,
    utilities: Res<Utilities>,
    loadout: Res<Loadout>,
    armory: Res<Armory>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<ShopViewModel>,
) {
    if !nearby.is_changed()
        && !sold.is_changed()
        && !scrap.is_changed()
        && !utilities.is_changed()
        && !loadout.is_changed()
        && !armory.is_changed()
        && !strings.is_changed()
    {
        return;
    }
    let Some(place) = &nearby.0 else {
        return;
    };
    let gun = loadout.gun.kind;
    let describe = |ware: Ware| match ware {
        Ware::Utility(utility) => (
            utility_name(&strings, utility),
            utility_kind(&strings, utility),
            strings.text(&format!("utility.{}.description", utility.key())),
        ),
        Ware::Upgrade(upgrade) => {
            let mut kind = fits_line(&strings, upgrade);
            let held = armory.count(upgrade);
            if upgrade.only().is_some_and(|only| only != gun) {
                kind.push_str(&strings.text("shop.wrong_gun"));
            } else if held > 0 {
                kind.push_str(&strings.plain("shop.in_stash", &[("count", number(held))]));
            }
            (
                upgrade_name(&strings, upgrade),
                kind,
                strings.text(&format!("upgrade.{}.description", upgrade.key())),
            )
        }
        Ware::Gun(kind) => {
            let fitted = CarbonInline::text(strings.text(turret_label(gun)));
            (
                strings.text(turret_label(kind)),
                strings.plain("shop.gun", &[("gun", fitted)]),
                strings.text(&format!("garage.turret_description.{}", kind.key())),
            )
        }
    };
    let offer = |index: usize, ware: Ware| {
        let price = ware.price(&sold);
        if place.sold(&sold, index) {
            (strings.text("shop.sold"), false)
        } else if ware.owned(&utilities, &loadout) {
            (strings.text("shop.owned"), false)
        } else if scrap.0 < price {
            let arguments = [
                ("price", number(price)),
                ("missing", number(price - scrap.0)),
            ];
            (strings.plain("shop.short", &arguments), false)
        } else {
            let arguments = [("price", number(price))];
            (strings.plain("shop.buy", &arguments), true)
        }
    };
    let rows = place
        .stock
        .iter()
        .enumerate()
        .map(|(index, &ware)| {
            let (name, kind, description) = describe(ware);
            let (button, can_buy) = offer(index, ware);
            ShopRow {
                name,
                kind,
                description,
                button,
                can_buy,
            }
        })
        .collect();
    view_model.set_if_neq(ShopViewModel {
        place: strings.text(match (place.trade, place.kind) {
            (Some(Trade::Outfitter), _) => "shop.outfitter",
            (Some(_), _) => "shop.gunsmith",
            (_, SiteKind::Farm) => "shop.farm",
            (_, SiteKind::Town) => "shop.town",
            _ => "shop.warehouse",
        }),
        scrap: strings.plain("hud.scrap", &[("scrap", number(scrap.0))]),
        rows,
    });
}

pub(crate) fn buy_ware(
    activate: On<Activate>,
    buttons: Query<&BuyButton>,
    view_model: Res<ShopViewModel>,
    mut requests: ResMut<BuyRequests>,
) {
    if let Ok(button) = buttons.get(activate.entity)
        && view_model.rows.get(button.0).is_some_and(|row| row.can_buy)
    {
        requests.0.push(button.0);
    }
}

pub(crate) fn shop_projection(
    mut commands: Commands,
    view_model: Res<ShopViewModel>,
    added: Query<(), Added<ShopText>>,
    mut texts: Query<(&ShopText, &mut Text)>,
    mut rows: Query<(&ShopRowNode, &mut Node, &mut Visibility)>,
    buttons: Query<(Entity, &BuyButton, Has<InteractionDisabled>)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let vm = &*view_model;
    let row = |index: usize, field: fn(&ShopRow) -> &String| vm.rows.get(index).map(field);
    for (part, mut text) in &mut texts {
        let next = match *part {
            ShopText::Place => Some(&vm.place),
            ShopText::Scrap => Some(&vm.scrap),
            ShopText::Name(index) => row(index, |row| &row.name),
            ShopText::Kind(index) => row(index, |row| &row.kind),
            ShopText::Description(index) => row(index, |row| &row.description),
            ShopText::Button(index) => row(index, |row| &row.button),
        };
        if let Some(next) = next
            && text.0 != *next
        {
            text.0.clone_from(next);
        }
    }
    for (row, mut node, mut visibility) in &mut rows {
        let (display, shown) = if row.0 < vm.rows.len() {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != display {
            node.display = display;
        }
        visibility.set_if_neq(shown);
    }
    for (entity, button, disabled) in &buttons {
        let can_buy = vm.rows.get(button.0).is_some_and(|row| row.can_buy);
        if can_buy && disabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else if !can_buy && !disabled {
            commands.entity(entity).insert(InteractionDisabled);
        }
    }
}
