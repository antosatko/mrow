//! BSN scene for the vehicle designer: the car and the tree of what is
//! fitted to it on a canvas, and below it the tray of loose parts beside the
//! details of the one pointed at. `ui/gun_building.rs` fills it.

use bevy::{
    feathers::{
        controls::{FeathersScrollbar, ScrollbarGutter},
        focus::FocusIndicator,
    },
    input_focus::tab_navigation::TabIndex,
    picking::{cursor::EntityCursor, hover::Hovered},
    prelude::*,
    ui_widgets::{Button, ControlOrientation, ScrollArea},
    window::SystemCursorIcon,
};
use mrow_ui::{
    CarbonButtonTone, CarbonDropTarget, CarbonRichText, CarbonTextTone, CarbonTheme, Chooser,
    WindowSize, WindowSpec, action_button, chooser_row, rich_label, rich_text,
};

use crate::car_editor::{EditorBox, EditorButton};
use crate::gun_building::{
    BuildButton, BuildLine, BuildPart, BuildText, CAR, CARD, FILTERS, NODES, TRAY,
    activate_build_button, drop_part,
};
use mrow_gameplay::ui_stack::UiLayer;

use super::{
    car_editor::{car_stage, editor_box, editor_pages, view_choice},
    preview::car_preview,
    window::{game_window, when},
};

/// Width kept for a column's scrollbar.
const GUTTER: f32 = 12.0;
/// Width of the car on the editor's page.
const CAR_STAGE: f32 = 600.0;
/// The most sockets an upgrade fits.
const EDGES: usize = 3;

/// Without `weapons` the car has only its utilities.
/// With `parts` the car itself can be rebuilt on a second page.
pub(crate) fn gun_building_panel(weapons: bool, parts: bool) -> impl Scene {
    let (title, help, size) = if weapons {
        ("gun_building.title", "gun_building.help", WindowSize::Sheet)
    } else {
        (
            "gun_building.utilities_title",
            "gun_building.utilities_help",
            WindowSize::Sheet,
        )
    };
    let spec = WindowSpec::new(title, size)
        .with_help(title, help)
        .closable();
    let pages = when(
        parts,
        bsn_list! {
            @chooser_row(Chooser::Page)
            Children [
                @view_choice(Chooser::Page, "car_editor.designer", EditorButton::Open(false))
                --
                @view_choice(Chooser::Page, "car_editor.editor", EditorButton::Open(true))
            ]
        },
    );
    let editor = when(parts, bsn_list! { @editor() });
    let energy = when(weapons, bsn_list! { @energy() });
    bsn! {
        @game_window(31, UiLayer::GunBuilding, spec, bsn_list! {
            {pages}
            --
            @editor_box(EditorBox::Designer, bsn_list! {
            {energy}
            --
            @canvas()
            --
            Node {
                width: percent(100),
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(210),
                column_gap: px(14),
            }
            Children [
                @tray()
                --
                @details()
            ]
            })
            Node { flex_grow: 1.0, row_gap: px(12) }
            --
            {editor}
        })
    }
}

/// The car and its stats beside its parts and paint.
fn editor() -> impl Scene {
    bsn! {
        @editor_box(EditorBox::Editor, bsn_list! {
            Node {
                width: px(CAR_STAGE),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
            }
            Children [ {car_stage(CAR_STAGE)} ]
            --
            Node {
                flex_grow: 1.0,
                flex_basis: px(380),
                min_width: px(300),
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
            }
            Children [ {editor_pages()} ]
        })
        Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(22),
            row_gap: px(16),
        }
    }
}

/// What a shot costs against the reactor, as a sentence and a bar.
fn energy() -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(14),
        }
        Children [
            @build_line(BuildLine::Energy, 24, 13.0, CarbonTextTone::Muted)
            --
            Node {
                flex_grow: 1.0,
                height: px(8),
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(px(4)),
            }
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
            Children [
                @energy_bar(BuildPart::EnergyGhost)
                --
                @energy_bar(BuildPart::EnergyFill)
            ]
        ]
    }
}

fn energy_bar(part: BuildPart) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            height: percent(100),
            border_radius: BorderRadius::all(px(4)),
        }
        template(move |_| Ok(part))
        BackgroundColor(Color::NONE)
    }
}

/// The car and its tree. It scrolls sideways, with a scrollbar, where the
/// window is narrow.
fn canvas() -> impl Scene {
    let lines: Vec<_> = (0..NODES).map(link).collect();
    let cards: Vec<_> = (0..NODES).map(node_card).collect();
    bsn! {
        Node { width: percent(100), flex_shrink: 0.0 }
        Children [
            #tree
            Node {
                width: percent(100),
                overflow: Overflow::scroll_x(),
                border_radius: BorderRadius::all(px(4)),
            }
            ScrollArea
            template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
            Children [
                Node { flex_shrink: 0.0 }
                BuildPart::Canvas
                Children [
                    {lines}
                    --
                    Node { position_type: PositionType::Absolute }
                    BuildPart::Car
                    Children [ @car_preview(CAR.x) ]
                    --
                    {cards}
                ]
            ]
            --
            @FeathersScrollbar {
                @target: #tree,
                @orientation: {ControlOrientation::Horizontal}
            }
            Node {
                position_type: PositionType::Absolute,
                left: px(8),
                right: px(8),
                bottom: px(3),
                height: px(6),
            }
        ]
    }
}

/// The two halves of the line to a node.
fn link(index: usize) -> impl Scene {
    bsn! {
        // Laid over the canvas's corner, so both halves are placed on it.
        Node { position_type: PositionType::Absolute, left: px(0), top: px(0) }
        Pickable::IGNORE
        Children [
            Node { position_type: PositionType::Absolute, height: px(2) }
            template(move |_| Ok(BuildPart::Stub(index)))
            BackgroundColor(Color::NONE)
            Pickable::IGNORE
            --
            Node { position_type: PositionType::Absolute }
            template(move |_| Ok(BuildPart::Elbow(index)))
            BorderColor
            Pickable::IGNORE
        ]
    }
}

/// A place on the car: what it is for over what is fitted there.
fn node_card(index: usize) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            width: px(CARD.x),
            height: px(CARD.y),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
        }
        template(move |_| Ok(BuildPart::Card(index)))
        CarbonDropTarget
        on(drop_part)
        Children [
            @card_face(BuildPart::Face(index), BuildButton::Node(index))
            Children [
                Node {
                    width: px(4),
                    height: percent(100),
                    flex_shrink: 0.0,
                }
                template(move |_| Ok(BuildPart::Edge(index)))
                BackgroundColor(Color::NONE)
                Pickable::IGNORE
                --
                @card_words(BuildText::NodeTag(index), BuildText::NodeName(index))
            ]
        ]
    }
}

/// A loose part, drawn like the place it goes to.
fn tray_card(index: usize) -> impl Scene {
    let edges: Vec<_> = (0..EDGES).map(|edge| tray_edge(index, edge)).collect();
    bsn! {
        Node {
            width: px(CARD.x + 12.0),
            height: px(CARD.y),
            flex_shrink: 0.0,
        }
        template(move |_| Ok(BuildPart::TrayCard(index)))
        Children [
            @card_face(BuildPart::TrayFace(index), BuildButton::Tray(index))
            Children [
                Node {
                    width: px(4),
                    height: percent(100),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                }
                Pickable::IGNORE
                Children [ {edges} ]
                --
                @card_words(BuildText::TrayTag(index), BuildText::TrayName(index))
                --
                @card_text(BuildText::TrayCount(index), 12.0)
                Node { margin: UiRect::right(px(8)), flex_shrink: 0.0 }
            ]
        ]
    }
}

fn tray_edge(index: usize, edge: usize) -> impl Scene {
    bsn! {
        Node { width: percent(100), flex_grow: 1.0 }
        template(move |_| Ok(BuildPart::TrayEdge(index, edge)))
        BackgroundColor(Color::NONE)
        Pickable::IGNORE
    }
}

/// The button every card is.
fn card_face(part: BuildPart, button: BuildButton) -> impl Scene {
    bsn! {
        Button
        Hovered(false)
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Pointer)
        Node {
            width: percent(100),
            height: percent(100),
            overflow: Overflow::clip(),
            align_items: AlignItems::Center,
            column_gap: px(9),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
        }
        BackgroundColor(Color::NONE)
        BorderColor
        template(move |_| Ok(part))
        template(move |_| Ok(button))
        on(activate_build_button)
    }
}

fn card_words(tag: BuildText, name: BuildText) -> impl Scene {
    bsn! {
        Node {
            flex_grow: 1.0,
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(1),
        }
        // The card under the words is what is dragged and dropped on.
        Pickable::IGNORE
        Children [
            @card_text(tag, 11.0)
            --
            @card_text(name, 14.0)
        ]
    }
}

fn card_text(text: BuildText, size: f32) -> impl Scene {
    bsn! {
        Text("")
        template(move |_| Ok(text))
        TextFont { font_size: px(size) }
        TextLayout { linebreak: LineBreak::NoWrap }
        TextColor(Color::NONE)
        Pickable::IGNORE
    }
}

/// Lists the parts for one kind of place.
fn tab(index: usize) -> impl Scene {
    bsn! {
        @card_face(BuildPart::Tab(index), BuildButton::Tab(index))
        Node {
            width: Val::Auto,
            height: px(28),
            flex_shrink: 0.0,
            padding: UiRect::horizontal(px(10)),
        }
        Children [ @card_text(BuildText::Tab(index), 13.0) ]
    }
}

/// Loose parts: all of them, or those under one tab.
fn tray() -> impl Scene {
    let tabs: Vec<_> = (0..FILTERS.len()).map(tab).collect();
    let cards: Vec<_> = (0..TRAY).map(tray_card).collect();
    bsn! {
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            min_height: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
        }
        BuildPart::Tray
        CarbonDropTarget
        on(drop_part)
        Children [
            Node {
                width: percent(100),
                flex_shrink: 0.0,
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(6),
                row_gap: px(6),
            }
            Children [ {tabs} ]
            --
            @rich_label("gun_building.tray_empty", 24, 13.0, CarbonTextTone::Muted)
            BuildPart::TrayEmpty
            --
            @scrolling(bsn_list! {
                Node {
                    width: percent(100),
                    flex_wrap: FlexWrap::Wrap,
                    align_content: AlignContent::Start,
                    column_gap: px(8),
                    row_gap: px(8),
                }
                Children [ {cards} ]
            })
        ]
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

/// What the part pointed at, held or selected does. Always on screen.
fn details() -> impl Scene {
    bsn! {
        Node {
            width: px(380),
            flex_shrink: 0.0,
            min_height: px(0),
            padding: UiRect::all(px(14)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: px(8),
            border_radius: BorderRadius::all(px(4)),
        }
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            @card_text(BuildText::Title, 18.0)
            --
            @build_line(BuildLine::Kind, 16, 13.0, CarbonTextTone::Quiet)
            --
            @build_line(BuildLine::Body, 48, 14.0, CarbonTextTone::Muted)
            --
            @build_line(BuildLine::Change, 16, 14.0, CarbonTextTone::Muted)
            --
            @action_button("gun_building.remove", CarbonButtonTone::Secondary)
            BuildButton::Remove
            BuildPart::Remove
            on(activate_build_button)
        ]
    }
}

fn build_line(line: BuildLine, slots: usize, size: f32, tone: CarbonTextTone) -> impl Scene {
    bsn! {
        @rich_text(slots, size, tone, CarbonRichText::default())
        template(move |_| Ok(line))
    }
}
