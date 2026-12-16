//! The shared reference card scene, its buttons and fact rows, tip markers, and
//! section headers with tips.

use crate::strings::CarbonText;
use bevy::{
    feathers::focus::FocusIndicator,
    input::mouse::{MouseScrollUnit, MouseWheel},
    input_focus::{InputFocus, InputFocusVisible, tab_navigation::TabIndex},
    picking::{cursor::EntityCursor, events::PointerClick, hover::Hovered, pointer::PointerButton},
    prelude::*,
    ui::UiGlobalTransform,
    ui_widgets::{Activate, Button},
    window::{PrimaryWindow, SystemCursorIcon},
};

use super::*;
use crate::{
    CarbonButtonTone, CarbonHighlight, CarbonIcon, CarbonInline, CarbonRichText, CarbonTerm,
    CarbonTextTone, CarbonTheme,
    markup::{CarbonReferenceIndex, Markup, MarkupContext},
    rich_text::rich_text_links,
    strings::CarbonStrings,
    theme::CarbonButtonStyle,
    widgets::{CARBON_ICON_ATLAS_PATH, GlyphTone, carbon_icon},
};

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ReferenceCardRoot;

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ReferenceCardContent;

/// Parts of the card that projection fills.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReferencePart {
    #[default]
    Back,
    Icon,
    Category,
    Title,
    Paragraph(usize),
    Facts,
    FactsTitle,
    FactRow(usize),
    FactLabel(usize),
    FactValue(usize),
    Related,
    RelatedLine,
    /// Footer with "Open in glossary", shown for entries in `CarbonGlossary`.
    Glossary,
}

/// The shared reference card. Spawn it once at startup; it is hidden until a
/// trigger opens it and serves every screen.
pub fn reference_card() -> impl Scene {
    let paragraphs: Vec<_> = (0..PARAGRAPHS)
        .map(|index| {
            bsn! {
                @rich_text_links(PARAGRAPH_SLOTS, 14.0, CarbonTextTone::Ink)
                ReferencePart::Paragraph(index)
            }
        })
        .collect();
    let fact_rows: Vec<_> = (0..FACT_ROWS).map(fact_row).collect();
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: px(CARD_WIDTH),
            max_width: Val::Vw(92.0),
            flex_direction: FlexDirection::Column,
            overflow: Overflow::clip(),
            border: UiRect::all(px(1)),
        }
        ReferenceCardRoot
        Hovered(false)
        GlobalZIndex(300)
        Visibility::Hidden
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.52), px(0), px(14), px(0), px(40))
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().surface_deep)))
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line_strong)))
        Children [
            // Header: Back, icon, category and title, Close.
            Node {
                min_height: px(60),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: px(10),
                padding: UiRect::axes(px(12), px(10)),
                border: UiRect::bottom(px(1)),
            }
            template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
            Children [
                @card_button(CarbonIcon::Back)
                ReferencePart::Back
                on(|_activate: On<Activate>, mut card: ResMut<CarbonReferenceCard>| {
                    card.back();
                })
                --
                Node {
                    width: px(38),
                    height: px(38),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                }
                template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
                template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
                Children [
                    Node { width: px(24), height: px(24) }
                    ReferencePart::Icon
                    template(|ctx| {
                        let atlas = ctx.resource::<AssetServer>().load(CARBON_ICON_ATLAS_PATH);
                        Ok(ImageNode::new(atlas).with_mode(NodeImageMode::Stretch))
                    })
                ]
                --
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                }
                Children [
                    Text("")
                    ReferencePart::Category
                    TextFont { font_size: px(12) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                    --
                    Text("")
                    ReferencePart::Title
                    TextFont { font_size: px(17) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
                ]
                --
                @card_button(CarbonIcon::Close)
                on(|_activate: On<Activate>, mut card: ResMut<CarbonReferenceCard>| {
                    card.close();
                })
            ]
            --
            // Scrolling content: description, facts, related entries.
            Node {
                min_height: px(0),
                flex_shrink: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: px(11),
                padding: UiRect::new(px(15), px(15), px(13), px(15)),
                overflow: Overflow::scroll_y(),
            }
            ReferenceCardContent
            Children [
                {paragraphs}
                --
                Node {
                    flex_direction: FlexDirection::Column,
                    margin: UiRect::top(px(3)),
                    padding: UiRect::top(px(11)),
                    border: UiRect::top(px(1)),
                }
                ReferencePart::Facts
                template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
                Children [
                    Text("")
                    Node { margin: UiRect::bottom(px(7)) }
                    ReferencePart::FactsTitle
                    TextFont { font_size: px(13) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                    --
                    {fact_rows}
                ]
                --
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(7),
                    margin: UiRect::top(px(3)),
                    padding: UiRect::top(px(11)),
                    border: UiRect::top(px(1)),
                }
                ReferencePart::Related
                template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
                Children [
                    Text("")
                    CarbonText("carbon.related")
                    TextFont { font_size: px(13) }
                    template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
                    --
                    @rich_text_links(RELATED_SLOTS, 13.0, CarbonTextTone::Ink)
                    ReferencePart::RelatedLine
                ]
            ]
            --
            // Footer: jump to the entry in the game's glossary.
            Node {
                display: Display::None,
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::FlexEnd,
                padding: UiRect::axes(px(12), px(8)),
                border: UiRect::top(px(1)),
            }
            ReferencePart::Glossary
            template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
            Children [
                @card_text_button("carbon.open_in_glossary")
                on(open_in_glossary)
            ]
        ]
    }
}

/// Closes the card and asks the game to show its entry in the glossary.
fn open_in_glossary(
    _activate: On<Activate>,
    mut commands: Commands,
    mut card: ResMut<CarbonReferenceCard>,
) {
    if let Some(entry) = card.current {
        card.close();
        commands.trigger(GlossaryRequested { entry });
    }
}

/// Text button in the card footer. Like the header buttons it is not in the
/// tab order: the card is not a window, and the game offers a key instead.
fn card_text_button(label: &'static str) -> impl Scene {
    bsn! {
        Button
        Hovered(false)
        EntityCursor::System(SystemCursorIcon::Pointer)
        CarbonButtonStyle { tone: CarbonButtonTone::Ghost, selected: false }
        Node {
            min_height: px(29),
            padding: UiRect::axes(px(10), px(4)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            Text(label)
            CarbonText(label)
            Pickable::IGNORE
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().accent)))
        ]
    }
}

/// Square icon button in the card header.
fn card_button(icon: CarbonIcon) -> impl Scene {
    bsn! {
        Button
        Hovered(false)
        EntityCursor::System(SystemCursorIcon::Pointer)
        CarbonButtonStyle { tone: CarbonButtonTone::Ghost, selected: false }
        Node {
            width: px(29),
            height: px(29),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            @carbon_icon(icon, 18.0, GlyphTone::Muted)
        ]
    }
}

/// One label/value row of the facts table.
fn fact_row(index: usize) -> impl Scene {
    bsn! {
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: px(12),
            padding: UiRect::axes(px(0), px(6)),
            border: UiRect::bottom(px(1)),
        }
        ReferencePart::FactRow(index)
        template(|ctx| Ok(BorderColor::all(ctx.resource::<CarbonTheme>().line)))
        Children [
            Text("")
            ReferencePart::FactLabel(index)
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
            --
            Text("")
            ReferencePart::FactValue(index)
            TextLayout { justify: Justify::Right }
            TextFont { font_size: px(13) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
        ]
    }
}

/// Small round "?" next to a label or heading, replacing a caption: hovering
/// shows `entry`, clicking pins it.
pub fn tip_marker(entry: CarbonReference) -> impl Scene {
    let trigger = Some(entry);
    bsn! {
        Node {
            width: px(18),
            height: px(18),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(9)),
        }
        CarbonReferenceTrigger(trigger)
        ReferenceLink
        TabIndex(0)
        FocusIndicator
        EntityCursor::System(SystemCursorIcon::Help)
        on(reference_click)
        template(|ctx| Ok(BackgroundColor(ctx.resource::<CarbonTheme>().panel_alt)))
        Children [
            Text("?")
            Pickable::IGNORE
            TextFont { font_size: px(11) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().muted)))
        ]
    }
}

/// Section title followed by a `tip_marker` with what used to be its caption.
pub fn section_header_with_tip(title: &'static str, entry: CarbonReference) -> impl Scene {
    bsn! {
        Node {
            width: percent(100),
            min_height: px(24),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: px(7),
        }
        Children [
            Text(title)
            CarbonText(title)
            TextFont { font_size: px(15) }
            template(|ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().ink)))
            --
            @tip_marker(entry)
        ]
    }
}
