//! BSN scene for the shop window: the place's name, the player's scrap, and
//! a row per ware with what it does and a button to buy it. `ui/shop.rs`
//! fills it.

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::caption,
    },
    prelude::*,
};
use mrow_ui::{CarbonTheme, WindowSize, WindowSpec};

use super::window::game_window;
use crate::shop::{BuyButton, ShopRowNode, ShopText, buy_ware};
use mrow_gameplay::{shops::MAX_WARES, ui_stack::UiLayer};

pub(crate) fn shop_panel() -> impl Scene {
    let spec = WindowSpec::new("shop.title", WindowSize::Medium)
        .with_help("shop.title", "shop.help")
        .closable();
    let rows: Vec<_> = (0..MAX_WARES).map(ware_row).collect();
    bsn! {
        @game_window(32, UiLayer::Shop, spec, bsn_list! {
            Node {
                width: percent(100),
                flex_shrink: 0.0,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Baseline,
                column_gap: px(16),
            }
            Children [
                @shop_text(ShopText::Place, 15.0, true)
                --
                @shop_text(ShopText::Scrap, 18.0, false)
                Node { flex_shrink: 0.0 }
            ]
            --
            {rows}
        })
    }
}

fn shop_text(text: ShopText, size: f32, muted: bool) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(text))
        TextFont { font_size: px(size) }
        template(move |ctx| {
            let theme = ctx.resource::<CarbonTheme>();
            Ok(TextColor(if muted { theme.muted } else { theme.ink }))
        })
    }
}

fn ware_row(index: usize) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            padding: UiRect::all(px(12)),
            align_items: AlignItems::Center,
            column_gap: px(16),
            border_radius: BorderRadius::all(px(7)),
        }
        ShopRowNode(index)
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
            }
            Children [
                @shop_text(ShopText::Name(index), 16.0, false)
                --
                @shop_text(ShopText::Kind(index), 12.0, true)
                --
                @shop_text(ShopText::Description(index), 13.0, false)
            ]
            --
            @FeathersButton {
                @variant: ButtonVariant::Primary,
                @caption: bsn! { @caption("") template(move |_| Ok(ShopText::Button(index))) }
            }
            Node { width: px(170), flex_shrink: 0.0 }
            BuyButton(index)
            on(buy_ware)
        ]
    }
}
