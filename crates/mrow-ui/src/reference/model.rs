//! Reference entries (`CarbonReference`), their text and details, resolution,
//! glossary link types, and triggers.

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

/// A run of description text: plain words, or a link to another entry shown
/// as `label`.
#[derive(Clone, Copy, Debug)]
pub enum ReferenceSpan {
    Text(&'static str),
    Link(&'static str, &'static CarbonReference),
    /// Spans drawn as redaction bars until the reveal key is known.
    Censored(&'static str, &'static [ReferenceSpan]),
    /// Spans left out until the reveal key is known.
    Hidden(&'static str, &'static [ReferenceSpan]),
}

/// What the player has learned, as the game's own reveal keys. Gated
/// reference content (`ReferenceSpan::Censored`, `Hidden`, and
/// `CarbonReference::requires`) shows once its key is here, or always with
/// `reveal_all`.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct CarbonReveal {
    pub known: std::collections::HashSet<&'static str>,
    /// Shows all gated content regardless of progress.
    pub reveal_all: bool,
}

impl CarbonReveal {
    pub fn knows(&self, key: &str) -> bool {
        self.reveal_all || self.known.contains(key)
    }

    /// Whether the player knows `entry` exists.
    pub fn knows_entry(&self, entry: &CarbonReference) -> bool {
        entry.requires.is_none_or(|key| self.knows(key))
    }
}

/// The description of an entry.
#[derive(Clone, Copy, Debug)]
pub enum ReferenceBody {
    /// One plain paragraph, for simple tips.
    Plain(&'static str),
    /// Paragraphs of text and links.
    Paragraphs(&'static [&'static [ReferenceSpan]]),
    /// Title, category, body, and facts come from the strings database under
    /// this key; see `CarbonReference::localized`.
    Strings(&'static str),
}

/// One reference-card entry.
#[derive(Clone, Copy)]
pub struct CarbonReference {
    pub title: &'static str,
    /// Line above the title, such as "Resource / Material" or "Screen guide".
    pub category: &'static str,
    pub icon: CarbonIcon,
    /// Colour of the icon and title.
    pub highlight: CarbonHighlight,
    pub body: ReferenceBody,
    /// Heading of the facts table; the table is omitted when `facts` is empty.
    pub facts_title: &'static str,
    /// Label and value rows. Up to six are shown.
    pub facts: &'static [(&'static str, &'static str)],
    /// Entries listed under "Related".
    pub related: &'static [&'static CarbonReference],
    /// Reveal key the player must know before the entry is shown; see
    /// `CarbonReveal`.
    pub requires: Option<&'static str>,
    /// Adds what static text cannot hold, such as an item's stats from game
    /// data: called when the card is shown, after the entry's own text.
    pub details: Option<ReferenceDetailsFn>,
}

/// Builds the parts of a card that come from game data.
pub type ReferenceDetailsFn = fn(&ReferenceText<'_>) -> ReferenceDetails;

/// Parts of a card from `CarbonReference::details`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReferenceDetails {
    /// Replaces the category line, as with an item's rarity ("Epic item").
    pub category: Option<String>,
    /// Paragraphs after the entry's own, such as an item's effects.
    pub paragraphs: Vec<CarbonRichText>,
    /// Facts table heading, used when the entry has none of its own.
    pub facts_title: Option<String>,
    /// Facts rows after the entry's own.
    pub facts: Vec<(String, String)>,
}

impl CarbonReference {
    /// A short tip: a title and one paragraph, replacing an on-screen caption.
    pub const fn tip(title: &'static str, text: &'static str) -> Self {
        Self {
            title,
            category: "carbon.category.tip",
            icon: CarbonIcon::Book,
            highlight: CarbonHighlight::Accent,
            body: ReferenceBody::Plain(text),
            facts_title: "",
            facts: &[],
            related: &[],
            requires: None,
            details: None,
        }
    }

    /// A window's help entry, shown by its "?" control.
    pub const fn guide(title: &'static str, text: &'static str) -> Self {
        Self {
            category: "carbon.category.guide",
            icon: CarbonIcon::Quest,
            ..Self::tip(title, text)
        }
    }

    /// An entry whose text lives in the strings database under `key`:
    /// `<key>.title`, `<key>.category`, `<key>.body` (a list of markup
    /// paragraphs), `<key>.facts_title`, and `<key>.facts` (a list of
    /// `"Label | Value"` rows). Set `related` and `requires` with `..`.
    pub const fn localized(
        key: &'static str,
        icon: CarbonIcon,
        highlight: CarbonHighlight,
    ) -> Self {
        Self {
            title: "",
            category: "",
            icon,
            highlight,
            body: ReferenceBody::Strings(key),
            facts_title: "",
            facts: &[],
            related: &[],
            requires: None,
            details: None,
        }
    }

    /// The strings key of a localized entry.
    pub const fn strings_key(&self) -> Option<&'static str> {
        match self.body {
            ReferenceBody::Strings(key) => Some(key),
            _ => None,
        }
    }

    /// The entry's text for display: from the strings database for a
    /// localized entry, from its fields otherwise. Gated text follows
    /// `text.reveal`, paragraphs left empty are dropped, and an entry the
    /// player does not know yet has its title replaced and its text redacted.
    pub fn resolve(&self, text: &ReferenceText) -> ResolvedReference {
        let known = text.reveal.knows_entry(self);
        let (title, category, mut paragraphs, facts_title, facts) = match self.body {
            ReferenceBody::Strings(key) => {
                let paragraphs = text
                    .strings
                    .list(&format!("{key}.body"))
                    .iter()
                    .map(|source| Markup::parse(source).render(&text.markup()))
                    .collect();
                let facts = text
                    .strings
                    .list(&format!("{key}.facts"))
                    .iter()
                    .map(|row| {
                        // Cells are markup too, so a fact can name a bound key.
                        let cell = |source: &str| {
                            Markup::parse(source.trim())
                                .render(&text.markup())
                                .plain_text()
                        };
                        match row.split_once('|') {
                            Some((label, value)) => (cell(label), cell(value)),
                            None => (cell(row), String::new()),
                        }
                    })
                    .collect::<Vec<_>>();
                let facts_title = if facts.is_empty() {
                    String::new()
                } else {
                    text.strings.text(&format!("{key}.facts_title"))
                };
                (
                    text.strings.text(&format!("{key}.title")),
                    text.strings.text(&format!("{key}.category")),
                    paragraphs,
                    facts_title,
                    facts,
                )
            }
            ReferenceBody::Plain(body) => (
                text.strings.text(self.title),
                text.strings.text(self.category),
                vec![Markup::parse(&text.strings.text(body)).render(&text.markup())],
                self.facts_title.to_owned(),
                self.static_facts(),
            ),
            ReferenceBody::Paragraphs(body) => (
                text.strings.text(self.title),
                text.strings.text(self.category),
                body.iter()
                    .map(|spans| {
                        let mut line = Vec::new();
                        push_spans(&mut line, spans, text.reveal, false);
                        CarbonRichText(line)
                    })
                    .collect(),
                self.facts_title.to_owned(),
                self.static_facts(),
            ),
        };
        let (mut category, mut facts_title, mut facts) = (category, facts_title, facts);
        if let Some(details) = self.details.map(|build| build(text)) {
            if let Some(line) = details.category {
                category = line;
            }
            paragraphs.extend(details.paragraphs);
            if facts_title.is_empty()
                && let Some(title) = details.facts_title
            {
                facts_title = title;
            }
            facts.extend(details.facts);
        }
        if !known {
            for paragraph in &mut paragraphs {
                *paragraph = redact_line(paragraph);
            }
        }
        paragraphs.retain(|paragraph| !paragraph.0.is_empty());

        let mut related = Vec::new();
        if known {
            for entry in self
                .related
                .iter()
                .filter(|entry| text.reveal.knows_entry(entry))
            {
                if !related.is_empty() {
                    related.push(CarbonInline::text("   "));
                }
                let label = entry.resolved_title(text);
                related.push(link_inline(crate::markup::intern(&label), entry));
            }
        }

        ResolvedReference {
            title: if known {
                title
            } else {
                text.strings.text(UNKNOWN_TITLE_KEY)
            },
            category,
            paragraphs,
            facts_title,
            facts: if known { facts } else { Vec::new() },
            related: CarbonRichText(related),
            known,
        }
    }

    /// The title alone, as `resolve` would show it to a player who knows it.
    pub fn resolved_title(&self, text: &ReferenceText) -> String {
        match self.body {
            ReferenceBody::Strings(key) => text.strings.text(&format!("{key}.title")),
            _ => text.strings.text(self.title),
        }
    }

    fn static_facts(&self) -> Vec<(String, String)> {
        self.facts
            .iter()
            .map(|(label, value)| ((*label).to_owned(), (*value).to_owned()))
            .collect()
    }
}

/// What resolving an entry's text needs.
#[derive(Clone, Copy)]
pub struct ReferenceText<'a> {
    pub strings: &'a CarbonStrings,
    pub index: &'a CarbonReferenceIndex,
    pub reveal: &'a CarbonReveal,
}

impl<'a> ReferenceText<'a> {
    fn markup(&self) -> MarkupContext<'a> {
        MarkupContext {
            index: self.index,
            reveal: self.reveal,
            args: &[],
            shared: self.strings.shared_arguments(),
        }
    }
}

/// An entry's text, ready to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedReference {
    pub title: String,
    pub category: String,
    pub paragraphs: Vec<CarbonRichText>,
    pub facts_title: String,
    pub facts: Vec<(String, String)>,
    /// Related entries the player knows, as linked terms.
    pub related: CarbonRichText,
    /// Whether the player knows the entry; unknown entries are redacted.
    pub known: bool,
}

/// Strings key of the title shown for an unknown entry.
pub const UNKNOWN_TITLE_KEY: &str = "carbon.unknown_title";

fn redact_line(line: &CarbonRichText) -> CarbonRichText {
    CarbonRichText(
        line.0
            .iter()
            .map(|inline| CarbonInline::Redacted(CarbonRichText(vec![inline.clone()]).plain_text()))
            .collect(),
    )
}

fn push_spans(
    line: &mut Vec<CarbonInline>,
    spans: &[ReferenceSpan],
    reveal: &CarbonReveal,
    redacted: bool,
) {
    for span in spans {
        match *span {
            ReferenceSpan::Text(text) | ReferenceSpan::Link(text, _) if redacted => {
                line.push(CarbonInline::Redacted(text.to_owned()));
            }
            ReferenceSpan::Text(text) => line.push(CarbonInline::text(text)),
            ReferenceSpan::Link(label, entry) if reveal.knows_entry(entry) => {
                line.push(link_inline(label, entry));
            }
            // A link to an entry the player does not know is ordinary text.
            ReferenceSpan::Link(label, _) => line.push(CarbonInline::text(label)),
            ReferenceSpan::Censored(key, inner) => {
                push_spans(line, inner, reveal, redacted || !reveal.knows(key));
            }
            ReferenceSpan::Hidden(key, inner) => {
                if reveal.knows(key) {
                    push_spans(line, inner, reveal, redacted);
                }
            }
        }
    }
}

/// Localized entries are identified by their strings key, others by title
/// and category.
impl PartialEq for CarbonReference {
    fn eq(&self, other: &Self) -> bool {
        match (self.strings_key(), other.strings_key()) {
            (Some(a), Some(b)) => a == b,
            (None, None) => self.title == other.title && self.category == other.category,
            _ => false,
        }
    }
}

impl Eq for CarbonReference {}

/// Entries can link to each other in cycles, so only the identity is printed.
impl std::fmt::Debug for CarbonReference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CarbonReference")
            .field("title", &self.title)
            .field("category", &self.category)
            .field("strings_key", &self.strings_key())
            .finish_non_exhaustive()
    }
}

fn link_inline(label: &'static str, entry: &'static CarbonReference) -> CarbonInline {
    CarbonInline::Term(CarbonTerm {
        label,
        icon: None,
        highlight: entry.highlight,
        reference: Some(entry),
    })
}

/// The entries a game lists in its glossary. While the card shows one of
/// them it offers "Open in glossary". Empty (the default) hides that action,
/// for example on screens where the game has no glossary.
#[derive(Resource, Debug, Default)]
pub struct CarbonGlossary {
    pub entries: Vec<CarbonReference>,
}

impl CarbonGlossary {
    pub fn contains(&self, entry: &CarbonReference) -> bool {
        self.entries.contains(entry)
    }
}

/// Triggered when the player asks to see `entry` in the game's glossary from
/// the reference card. The card closes itself; the game opens its glossary.
#[derive(Event, Clone, Copy, Debug)]
pub struct GlossaryRequested {
    pub entry: CarbonReference,
}

/// Opens the reference card for this entry when the node (or a descendant)
/// is hovered. Hover-only unless the node also handles clicks (terms and
/// `tip_marker`s pin the card on click).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[require(Hovered)]
pub struct CarbonReferenceTrigger(pub Option<CarbonReference>);

/// A link inside the card: clicking it navigates the card to the entry.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReferenceLink(pub(crate) Option<&'static CarbonReference>);
