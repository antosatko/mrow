//! The HUD icon atlas (`CarbonIcon`), glyph tones, and icon and watermark
//! scenes.

use crate::strings::{CarbonText, CarbonUppercase};
use bevy::{
    app::Propagate,
    feathers::focus::FocusIndicator,
    feathers::{
        controls::{ButtonVariant, FeathersButton},
        display::caption,
        theme::{SurfaceLevel, ThemeBackgroundColor, ThemeContext},
        tokens,
    },
    input_focus::tab_navigation::TabIndex,
    picking::cursor::EntityCursor,
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::Button,
    window::SystemCursorIcon,
};

use super::*;
use crate::{
    CarbonButtonTone, CarbonDragItem, CarbonHighlight, CarbonReference, CarbonReferenceTrigger,
    CarbonSelection, CarbonStatus, CarbonTheme,
    reference::{ReferenceLink, reference_click},
    theme::{CarbonButtonStyle, CarbonTab},
};

pub const CARBON_ICON_ATLAS_PATH: &str = "ui/icons/hud-icons.png";
/// Must match `CELL_SIZE` in tools/build_icon_atlas.py.
const CARBON_ICON_ATLAS_CELL_SIZE: f32 = 64.0;
const CARBON_ICON_ATLAS_COLUMNS: u32 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarbonIcon {
    #[default]
    Contracts,
    Inventory,
    Character,
    Journal,
    Map,
    Trade,
    Workshop,
    Settings,
    Search,
    Add,
    Close,
    Back,
    Confirm,
    Coin,
    Health,
    Shield,
    Stamina,
    Sword,
    Compass,
    Book,
    Flask,
    Anvil,
    Mana,
    Skull,
    Key,
    Lock,
    Forward,
    Menu,
    Quest,
    Wood,
    Stone,
    Helmet,
    Amulet,
    Pauldrons,
    Cuirass,
    /// Gauntlet for the character's left hand (thumb pointing right on screen).
    GauntletLeft,
    /// Gauntlet for the character's right hand (thumb pointing left on screen).
    GauntletRight,
    Greaves,
    Boots,
}

impl CarbonIcon {
    /// Returns the crop rectangle for this icon in the shared HUD atlas.
    pub fn atlas_rect(self) -> Rect {
        let cell = match self {
            Self::Health => 0,
            Self::Shield => 1,
            Self::Sword => 2,
            Self::Mana => 3,
            Self::Stamina => 4,
            Self::Skull => 5,
            Self::Flask => 6,
            Self::Coin => 7,
            Self::Inventory => 8,
            Self::Key => 9,
            Self::Quest => 10,
            Self::Lock => 11,
            Self::Back => 12,
            Self::Forward => 13,
            Self::Confirm => 14,
            Self::Close => 15,
            Self::Menu => 16,
            Self::Settings => 17,
            Self::Contracts => 18,
            Self::Character => 19,
            Self::Journal | Self::Book => 20,
            Self::Map => 21,
            Self::Trade => 22,
            Self::Workshop | Self::Anvil => 23,
            Self::Search => 24,
            Self::Add => 25,
            Self::Compass => 26,
            Self::Wood => 27,
            Self::Stone => 28,
            Self::Helmet => 29,
            Self::Amulet => 30,
            Self::Pauldrons => 31,
            Self::Cuirass => 32,
            Self::GauntletLeft => 33,
            Self::GauntletRight => 34,
            Self::Greaves => 35,
            Self::Boots => 36,
        };

        let column = cell % CARBON_ICON_ATLAS_COLUMNS;
        let row = cell / CARBON_ICON_ATLAS_COLUMNS;
        let size = CARBON_ICON_ATLAS_CELL_SIZE;

        Rect::new(
            column as f32 * size,
            row as f32 * size,
            (column + 1) as f32 * size,
            (row + 1) as f32 * size,
        )
    }
}

#[derive(Clone, Copy)]
pub(crate) enum GlyphTone {
    /// Large, low-contrast glyph drawn behind a tile's text. The flag marks a
    /// selected tile, which uses the accent colour.
    Watermark(bool),
    /// Full-strength glyph in a highlight colour, such as a resource icon.
    Highlight(CarbonHighlight),
    /// Quiet control glyph, such as the reference card's Back and Close.
    Muted,
}

pub(crate) fn carbon_icon(icon: CarbonIcon, size: f32, tone: GlyphTone) -> impl Scene {
    let rect = icon.atlas_rect();

    bsn! {
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            Node {
                width: percent(100),
                height: percent(100),
            }
            template(move |ctx| {
                let theme = ctx.resource::<CarbonTheme>();
                let color = match tone {
                    GlyphTone::Watermark(selected) => {
                        let base = if selected { theme.accent } else { theme.muted };
                        base.with_alpha(0.45)
                    }
                    GlyphTone::Highlight(highlight) => theme.highlight(highlight),
                    GlyphTone::Muted => theme.muted,
                };
                let atlas = ctx.resource::<AssetServer>().load(CARBON_ICON_ATLAS_PATH);
                Ok(ImageNode::new(atlas)
                    .with_rect(rect)
                    .with_mode(NodeImageMode::Stretch)
                    .with_color(color))
            })
        ]
    }
}

/// Icon centred over its parent and absolutely positioned, so following
/// siblings (labels) draw on top of it.
pub(super) fn watermark(icon: CarbonIcon, size: f32, selected: bool) -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            top: px(0),
            left: px(0),
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
        }
        Children [
            @carbon_icon(icon, size, GlyphTone::Watermark(selected))
        ]
    }
}
