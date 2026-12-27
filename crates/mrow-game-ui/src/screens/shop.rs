//! BSN scene for the shop window: the place's name, the player's scrap, a
//! row for the delivery job, and a row per ware with what it does and a button to buy it. `ui/shop.rs`
//! fills it.

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::caption,
    },
    prelude::*,
};
use mrow_ui::{CarbonRichText, CarbonTextTone, CarbonTheme, WindowSize, WindowSpec, rich_text};

use super::window::game_window;
use crate::shop::{BuyButton, JOB_ROW, ShopLine, ShopRowNode, ShopText, buy_ware};
use mrow_gameplay::{shops::MAX_WARES, ui_stack::UiLayer};

pub(crate) fn shop_panel() -> impl Scene {
    let spec = WindowSpec::new("shop.title", WindowSize::Dock)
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
                Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column }
                Children [ @shop_line(ShopLine::Place, 24, 18.0, CarbonTextTone::Muted) ]
                --
                @shop_line(ShopLine::Scrap, 4, 24.0, CarbonTextTone::Ink)
                Node { flex_shrink: 0.0 }
            ]
            --
            @ware_row(JOB_ROW)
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

fn shop_line(line: ShopLine, slots: usize, size: f32, tone: CarbonTextTone) -> impl Scene {
    bsn! {
        @rich_text(slots, size, tone, CarbonRichText::default())
        template(move |_| Ok(line))
    }
}

fn ware_row(index: usize) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            padding: UiRect::vertical(px(12)),
            align_items: AlignItems::Center,
            column_gap: px(16),
            border: UiRect::top(px(1)),
        }
        ShopRowNode(index)
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
        Children [
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
            }
            Children [
                @shop_text(ShopText::Name(index), 18.0, false)
                --
                @shop_line(ShopLine::Kind(index), 24, 12.0, CarbonTextTone::Quiet)
                --
                @shop_line(ShopLine::Description(index), 48, 14.0, CarbonTextTone::Muted)
            ]
            --
            @FeathersButton {
                @variant: ButtonVariant::Primary,
                @caption: bsn! { @caption("") template(move |_| Ok(ShopText::Button(index))) }
            }
            Node { width: px(170), height: px(38), flex_shrink: 0.0 }
            BuyButton(index)
            on(buy_ware)
        ]
    }
}
