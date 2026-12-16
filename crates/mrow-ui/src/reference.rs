//! Reference cards, ported from the UI design (`designs/ui`, "reference card").
//!
//! One shared card explains whatever the player points at. Any node becomes a
//! trigger by carrying `CarbonReferenceTrigger`; highlighted terms in
//! `rich_text` and `tip_marker`s are triggers too. Behaviour follows the
//! design:
//!
//! - The card opens after a 600 ms hover dwell; leaving before then cancels
//!   it. It stays open while the pointer is on the trigger or the card, and
//!   closes 180 ms after leaving both.
//! - Clicking a term or tip marker opens the card at once and pins it. Other
//!   triggers (tiles, cells, the window "?") are hover-only so their clicks
//!   keep their primary action.
//! - The card can nest: links in its text and its Related list open the
//!   linked entry in the same card, pin it, and remember the way back. Back
//!   (or Escape) returns one level; Close, Escape at the first level, or a
//!   press outside the card closes it.
//! - The card opens below its trigger, or above when only that fits, and keeps
//!   that side and its trigger-facing edge while navigating, so entries of
//!   different lengths do not make it jump.
//!
//! - Content can wait for player progress. `ReferenceSpan::Censored` text is
//!   drawn as redaction bars and `ReferenceSpan::Hidden` text is left out until
//!   its key is in `CarbonReveal`; a paragraph left empty is not shown. An
//!   entry with `requires` is unknown until then: links to it are plain text,
//!   Related omits it, and a card showing it hides its title and text.
//! - When the shown entry is listed in `CarbonGlossary`, the card ends with an
//!   "Open in glossary" action. It triggers `GlossaryRequested` with the entry
//!   and closes the card; the game decides how to show its glossary.
//!
//! Entries are `CarbonReference` values. Linked entries are `&'static`, so a
//! game declares its glossary as `static` items that may link to each other
//! in cycles. Spawn `reference_card` once; it serves every screen.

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

use crate::{
    CarbonButtonTone, CarbonHighlight, CarbonIcon, CarbonInline, CarbonRichText, CarbonTerm,
    CarbonTextTone, CarbonTheme,
    markup::{CarbonReferenceIndex, Markup, MarkupContext},
    rich_text::rich_text_links,
    strings::CarbonStrings,
    theme::CarbonButtonStyle,
    widgets::{CARBON_ICON_ATLAS_PATH, GlyphTone, carbon_icon},
};

mod card;
mod model;
mod systems;

pub use card::*;
pub use model::*;
pub use systems::*;

/// Hover dwell before a card opens, in seconds.
const OPEN_DELAY_SECONDS: f32 = 0.6;
/// Grace period after the pointer leaves the trigger and card, in seconds.
const CLOSE_DELAY_SECONDS: f32 = 0.18;
const CARD_WIDTH: f32 = 360.0;
/// Distance kept from the window edges.
const CARD_MARGIN: f32 = 12.0;
/// Gap between the trigger and the card.
const CARD_GAP: f32 = 8.0;
const PARAGRAPHS: usize = 4;
const PARAGRAPH_SLOTS: usize = 64;
const FACT_ROWS: usize = 6;
const RELATED_SLOTS: usize = 16;
/// Pixels scrolled per mouse-wheel line.
const SCROLL_LINE_PIXELS: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CardSide {
    Below,
    Above,
}

/// State of the shared reference card. Read `is_open` to let the card take
/// Escape and outside clicks before other UI does.
#[derive(Resource, Debug, Default)]
pub struct CarbonReferenceCard {
    /// The node the card is attached to.
    trigger: Option<Entity>,
    current: Option<CarbonReference>,
    /// Entries to return to with Back, most recent last.
    history: Vec<CarbonReference>,
    pinned: bool,
    side: Option<CardSide>,
    /// The most specific trigger under the pointer.
    hovered_trigger: Option<Entity>,
    /// Trigger being dwelt on and for how long.
    dwell: Option<(Entity, f32)>,
    close_elapsed: f32,
}

impl CarbonReferenceCard {
    pub fn is_open(&self) -> bool {
        self.current.is_some()
    }

    /// The entry the card shows, if it is open.
    pub fn current(&self) -> Option<CarbonReference> {
        self.current
    }

    fn open(&mut self, trigger: Entity, entry: CarbonReference, pinned: bool) {
        *self = Self {
            trigger: Some(trigger),
            current: Some(entry),
            pinned,
            hovered_trigger: self.hovered_trigger,
            ..default()
        };
    }

    pub fn close(&mut self) {
        *self = Self {
            hovered_trigger: self.hovered_trigger,
            ..default()
        };
    }

    /// Shows `next` in the open card, remembering the current entry for Back.
    fn navigate(&mut self, next: CarbonReference) {
        if let Some(current) = self.current.replace(next) {
            self.history.push(current);
        }
        self.pinned = true;
    }

    /// Returns to the previous entry. Returns false at the first level.
    fn back(&mut self) -> bool {
        match self.history.pop() {
            Some(previous) => {
                self.current = Some(previous);
                true
            }
            None => false,
        }
    }

    /// A click on a term pins its card, or closes the card if it is already
    /// pinned to that term.
    fn toggle_pin(&mut self, trigger: Entity, entry: CarbonReference) {
        if self.trigger == Some(trigger) && self.is_open() {
            if self.pinned {
                self.close();
            } else {
                self.pinned = true;
            }
        } else {
            self.open(trigger, entry, true);
        }
    }
}
