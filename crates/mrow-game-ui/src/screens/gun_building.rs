//! BSN scene for the gun-building window, in three columns that fill the
//! window: the stash of loose upgrades (scrolling on its own), tabs over the
//! gun's socket tree or a slot's utilities (scrolling on its own), and a details panel that
//! stays put. `ui/gun_building.rs` fills it.

use bevy::{
    feathers::{
        controls::{ButtonVariant, FeathersButton, FeathersScrollbar, ScrollbarGutter},
        display::caption,
    },
    prelude::*,
    ui_widgets::{ControlOrientation, ScrollArea},
};
use mrow_ui::{
    CarbonTab, CarbonTheme, WindowSize, WindowSpec, muted_text, screen_tab, screen_tabs,
    section_header,
};

use crate::gun_building::{
    BuildButton, BuildRow, BuildText, BuildView, SOCKET_ROWS, SocketIndent, UTILITY_ROWS,
    activate_build_button,
};
use mrow_gameplay::{
    ui_stack::UiLayer,
    utilities::UtilitySlot,
    weapons::{Socket, Upgrade},
};

use super::window::{game_window, when};

/// Width kept for a column's scrollbar.
const GUTTER: f32 = 12.0;

/// Without `weapons` the window is only for swapping utilities.
pub(crate) fn gun_building_panel(weapons: bool) -> impl Scene {
    let (title, help, size) = if weapons {
        ("gun_building.title", "gun_building.help", WindowSize::Large)
    } else {
        (
            "gun_building.utilities_title",
            "gun_building.utilities_help",
            WindowSize::Medium,
        )
    };
    let spec = WindowSpec::new(title, size)
        .with_help(title, help)
        .closable();
    // The small window is as high as what is in it, and a list that scrolls
    // has no height of its own.
    let height = if weapons { 0.0 } else { 330.0 };
    let rows = if weapons { SOCKET_ROWS } else { 0 };
    let sockets: Vec<_> = (0..rows).map(socket_row).collect();
    let stash = when(weapons, bsn_list! { @stash_column() });
    let gun_tab = when(
        weapons,
        bsn_list! { @view_tab("gun_building.view.gun", BuildView::Gun) },
    );
    let utilities: Vec<_> = (0..UTILITY_ROWS).map(utility_button).collect();
    bsn! {
        @game_window(31, UiLayer::GunBuilding, spec, bsn_list! {
            Node {
                width: percent(100),
                flex_grow: 1.0,
                min_width: px(0),
                min_height: px(height),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Stretch,
                column_gap: px(16),
            }
            Children [
                {stash}
                --
                // The socket tree, or the utilities.
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(260),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(8),
                }
                Children [
                    @screen_tabs()
                    Children [
                        {gun_tab}
                        --
                        @view_tab("gun_building.view.front", BuildView::Utilities(UtilitySlot::Front))
                        --
                        @view_tab("gun_building.view.back", BuildView::Utilities(UtilitySlot::Back))
                    ]
                    --
                    @build_text(BuildText::Energy, 13.0, true)
                    --
                    @warning_text(BuildText::EnergyOver, 13.0)
                    --
                    @muted_text("gun_building.no_utilities", 13.0)
                    BuildRow::NoUtilities
                    --
                    @scrolling(bsn_list! { {sockets} -- {utilities} })
                ]
                --
                @details()
            ]
        })
    }
}

/// The loose upgrades and their filters.
fn stash_column() -> impl Scene {
    let stash: Vec<_> = (0..Upgrade::ALL.len()).map(stash_button).collect();
    bsn! {
        Node {
            width: px(250),
            flex_shrink: 0.0,
            min_height: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
        }
        Children [
            @section_header("gun_building.stash")
            --
            @screen_tabs()
            Children [
                @filter_tab("gun_building.filter.all", None, true)
                --
                @filter_tab("gun_building.socket.barrel", Some(Socket::Barrel), false)
                --
                @filter_tab("gun_building.socket.round", Some(Socket::Round), false)
                --
                @filter_tab("gun_building.socket.trail", Some(Socket::Trail), false)
                --
                @filter_tab("gun_building.socket.hit", Some(Socket::Hit), false)
                --
                @filter_tab("gun_building.socket.blast", Some(Socket::Blast), false)
            ]
            --
            @muted_text("gun_building.stash_empty", 13.0)
            BuildRow::StashEmpty
            --
            @muted_text("gun_building.filter_empty", 13.0)
            BuildRow::FilterEmpty
            --
            @scrolling(bsn_list! { {stash} })
        ]
    }
}

/// A tab choosing what the middle column shows.
fn view_tab(label: &'static str, view: BuildView) -> impl Scene {
    bsn! {
        @screen_tab(label, view == BuildView::Gun)
        template(move |_| Ok(BuildButton::View(view)))
        on(activate_build_button)
    }
}

/// An owned utility; picking it fits it.
fn utility_button(index: usize) -> impl Scene {
    bsn! {
        @FeathersButton {
            @variant: ButtonVariant::Normal,
            @caption: bsn! { @caption("") template(move |_| Ok(BuildText::UtilityLabel(index))) }
        }
        Node { width: percent(100), flex_shrink: 0.0 }
        CarbonTab { selected: false }
        template(move |_| Ok(BuildButton::Utility(index)))
        template(move |_| Ok(BuildRow::Utility(index)))
        on(activate_build_button)
    }
}

/// A stash filter by socket tag (`None` shows everything).
fn filter_tab(label: &'static str, filter: Option<Socket>, selected: bool) -> impl Scene {
    bsn! {
        @screen_tab(label, selected)
        template(move |_| Ok(BuildButton::Filter(filter)))
        on(activate_build_button)
    }
}

/// A column part that fills the height left and scrolls on its own, with a
/// slim scrollbar while its rows do not fit.
pub(super) fn scrolling(rows: impl SceneList) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            flex_direction: FlexDirection::Column,
            padding: UiRect { right: px(GUTTER) },
        }
        // Room for the scrollbar, reclaimed while the rows fit.
        ScrollbarGutter(px(GUTTER))
        Children [
            #rows
            Node {
                width: percent(100),
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                overflow: Overflow::scroll_y(),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
            }
            ScrollArea
            Children [ {rows} ]
            --
            @FeathersScrollbar {
                @target: #rows,
                @orientation: {ControlOrientation::Vertical}
            }
            Node {
                position_type: PositionType::Absolute,
                right: px(2),
                top: px(0),
                bottom: px(0),
                width: px(6),
            }
        ]
    }
}

/// What the hovered or held upgrade does. Always on screen.
fn details() -> impl Scene {
    bsn! {
        Node {
            width: px(280),
            flex_shrink: 0.0,
            min_height: px(0),
            padding: UiRect::all(px(12)),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border_radius: BorderRadius::all(px(7)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            @build_text(BuildText::DetailTitle, 17.0, false)
            --
            @build_text(BuildText::Fits, 12.0, true)
            --
            @build_text(BuildText::Detail, 14.0, false)
            --
            @build_text(BuildText::Holding, 13.0, true)
        ]
    }
}

fn build_text(text: BuildText, size: f32, muted: bool) -> impl Scene {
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

/// Text in the theme's danger red, for budget warnings.
fn warning_text(text: BuildText, size: f32) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(text))
        TextFont { font_size: px(size) }
        template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().danger)))
    }
}

/// A stash row: one upgrade and how many the stash holds.
fn stash_button(index: usize) -> impl Scene {
    bsn! {
        @FeathersButton {
            @variant: ButtonVariant::Normal,
            @caption: bsn! { @caption("") template(move |_| Ok(BuildText::StashLabel(index))) }
        }
        Node { width: percent(100), flex_shrink: 0.0 }
        CarbonTab { selected: false }
        template(move |_| Ok(BuildButton::Stash(index)))
        template(move |_| Ok(BuildRow::Stash(index)))
        on(activate_build_button)
    }
}

/// A socket row: indent for its depth, what the socket is for, and a
/// button with what is fitted there.
fn socket_row(row: usize) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(10),
        }
        template(move |_| Ok(BuildRow::Socket(row)))
        Children [
            Node { width: px(0), flex_shrink: 0.0 }
            template(move |_| Ok(SocketIndent(row)))
            --
            Node { width: px(86), flex_shrink: 0.0 }
            Children [
                @build_text(BuildText::SocketName(row), 13.0, true)
            ]
            --
            @FeathersButton {
                @variant: ButtonVariant::Normal,
                @caption: bsn! { @caption("") template(move |_| Ok(BuildText::SocketLabel(row))) }
            }
            Node { flex_grow: 1.0 }
            CarbonTab { selected: false }
            template(move |_| Ok(BuildButton::Socket(row)))
            on(activate_build_button)
            --
            @warning_text(BuildText::SocketOver(row), 12.0)
            Node { flex_shrink: 0.0 }
        ]
    }
}
