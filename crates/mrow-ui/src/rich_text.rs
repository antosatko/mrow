//! Running text with highlighted game terms.
//!
//! `rich_text` authors a wrapping row of word slots. Setting its
//! `CarbonRichText` component fills the slots: ordinary words use the line's
//! base colour, and each `CarbonTerm` is drawn as a coloured word or, when it
//! has an icon, as the tinted icon alone. Every word sits in its own slot so the
//! line wraps between words like ordinary text.
//!
//! `CarbonInline::Redacted` text is drawn as one bar per word, the width of
//! the word, so censored content keeps its shape without being readable. The
//! slot holds placeholder letters, never the hidden word.
//!
//! A term with a `reference` opens the shared reference card (see
//! `reference`) when hovered, and pins it when clicked. Inside the card,
//! lines are authored with `rich_text_links`, where terms are links that
//! navigate the card instead.

use bevy::{picking::cursor::EntityCursor, prelude::*, window::SystemCursorIcon};

use crate::{
    CarbonHighlight, CarbonIcon, CarbonReference, CarbonReferenceTrigger, CarbonReveal,
    CarbonStatus, CarbonTextTone, CarbonTheme,
    markup::{CarbonReferenceIndex, intern},
    reference::{ReferenceLink, reference_click},
    strings::CarbonStrings,
    widgets::CARBON_ICON_ATLAS_PATH,
};

/// Word spacing as a fraction of the font size.
const WORD_SPACING_EM: f32 = 0.28;
/// Inline icon size as a fraction of the font size.
const ICON_SIZE_EM: f32 = 1.35;

/// A highlighted game term in running text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarbonTerm {
    /// The word shown in text.
    pub label: &'static str,
    /// When set, the term is drawn as this icon instead of its label.
    pub icon: Option<CarbonIcon>,
    pub highlight: CarbonHighlight,
    /// The reference-card entry the term explains.
    pub reference: Option<&'static CarbonReference>,
}

/// One piece of a rich line: plain text or a highlighted term.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CarbonInline {
    Text(String),
    Term(CarbonTerm),
    /// Censored text, drawn as a bar per word.
    Redacted(String),
    /// Text in a status colour, such as a gain in the positive colour or a
    /// cost in the danger colour.
    Status(String, CarbonStatus),
}

impl CarbonInline {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(value.into())
    }

    /// Words that stand out from the line without a meaning of their own,
    /// such as a figure or a key's name. They stay on one line.
    pub fn emphasis(value: &str) -> Self {
        Self::Term(CarbonTerm {
            label: intern(value),
            highlight: CarbonHighlight::Common,
            ..default()
        })
    }
}

/// Content of a `rich_text` line. Projection systems replace it to change the
/// line; Carbon fills the word slots from it.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct CarbonRichText(pub Vec<CarbonInline>);

impl CarbonRichText {
    /// The line as plain text, with each term written as its label.
    pub fn plain_text(&self) -> String {
        self.0
            .iter()
            .map(|inline| match inline {
                CarbonInline::Text(text) => text.clone(),
                CarbonInline::Term(term) => term.label.to_owned(),
                CarbonInline::Redacted(text) => redact(text),
                CarbonInline::Status(text, _) => text.clone(),
            })
            .collect()
    }
}

/// Font size and base colour of a rich line's ordinary words.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct CarbonRichStyle {
    font_size: f32,
    tone: CarbonTextTone,
    /// Terms are links inside the reference card rather than hover triggers.
    links: bool,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct RichSlot(usize);

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct RichWord;

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct RichIcon;

/// A wrapping line of up to `slots` words and terms. Words past the last slot
/// are joined into it as plain text, so size `slots` for the longest content.
/// `content` is the initial text; replace the `CarbonRichText` component to
/// change it.
pub fn rich_text(
    slots: usize,
    font_size: f32,
    tone: CarbonTextTone,
    content: CarbonRichText,
) -> impl Scene {
    let slots: Vec<_> = (0..slots)
        .map(|index| rich_slot(index, font_size, tone))
        .collect();
    bsn! {
        Node {
            min_width: px(0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
        }
        CarbonRichStyle { font_size, tone, links: false }
        template(move |_ctx| Ok(content.clone()))
        Children [
            {slots}
        ]
    }
}

/// Fills a rich line from the strings database: the markup at this key,
/// refreshed when the language or a shared argument changes. The rich
/// counterpart of `CarbonText`; projections may change the key. An empty key
/// leaves the line to its owner.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarbonRichLabel(pub &'static str);

/// A `rich_text` line showing the string at `key`.
pub fn rich_label(
    key: &'static str,
    slots: usize,
    font_size: f32,
    tone: CarbonTextTone,
) -> impl Scene {
    bsn! {
        @rich_text(slots, font_size, tone, CarbonRichText::default())
        CarbonRichLabel(key)
    }
}

/// Fills `CarbonRichLabel` lines when they appear or their text changes.
pub(crate) fn project_rich_labels(
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
    mut labels: Query<(Ref<CarbonRichLabel>, &mut CarbonRichText)>,
) {
    let all = strings.is_changed() || index.is_changed() || reveal.is_changed();
    for (label, mut line) in &mut labels {
        if !label.0.is_empty() && (all || label.is_changed()) {
            line.set_if_neq(strings.rich(label.0, &index, &reveal, &[]));
        }
    }
}

/// A `rich_text` line for the reference card, whose terms are links that
/// navigate the card. Content is set by the card's projection.
pub(crate) fn rich_text_links(slots: usize, font_size: f32, tone: CarbonTextTone) -> impl Scene {
    let slots: Vec<_> = (0..slots)
        .map(|index| rich_slot(index, font_size, tone))
        .collect();
    bsn! {
        Node {
            min_width: px(0),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
        }
        CarbonRichStyle { font_size, tone, links: true }
        CarbonRichText
        Children [
            {slots}
        ]
    }
}

fn rich_slot(index: usize, font_size: f32, tone: CarbonTextTone) -> impl Scene {
    let icon_size = (font_size * ICON_SIZE_EM).round();
    bsn! {
        Node {
            display: Display::None,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
        }
        RichSlot(index)
        CarbonReferenceTrigger
        ReferenceLink
        on(reference_click)
        Children [
            Text("")
            RichWord
            BackgroundColor(Color::NONE)
            TextFont { font_size: px(font_size) }
            template(move |ctx| Ok(TextColor(ctx.resource::<CarbonTheme>().text_tone(tone))))
            --
            Node {
                display: Display::None,
                width: px(icon_size),
                height: px(icon_size),
            }
            RichIcon
            template(|ctx| {
                let atlas = ctx.resource::<AssetServer>().load(CARBON_ICON_ATLAS_PATH);
                Ok(ImageNode::new(atlas).with_mode(NodeImageMode::Stretch))
            })
        ]
    }
}

/// Placeholder letters of the same length as `text`, keeping whitespace.
fn redact(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_whitespace() {
                character
            } else {
                'x'
            }
        })
        .collect()
}

/// One word or term placed in a slot.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Token {
    word: String,
    term: Option<CarbonTerm>,
    /// Drawn as a bar instead of text.
    redacted: bool,
    /// Drawn in this status colour instead of the line's tone.
    status: Option<CarbonStatus>,
    /// Whether whitespace separates this token from the next one.
    space_after: bool,
}

/// Splits a line into word and term tokens, keeping track of where the source
/// had whitespace so punctuation stays attached ("2 ⦿." has no gap before
/// the full stop). Tokens beyond `max_slots` are merged into the last one.
fn tokenize(content: &[CarbonInline], max_slots: usize) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut word: Option<String> = None;
    let mut word_status: Option<CarbonStatus> = None;
    let mut space_pending = false;

    let flush =
        |tokens: &mut Vec<Token>, word: &mut Option<String>, status: Option<CarbonStatus>| {
            if let Some(word) = word.take() {
                tokens.push(Token {
                    word,
                    term: None,
                    redacted: false,
                    status,
                    space_after: false,
                });
            }
        };
    let start_token = |tokens: &mut Vec<Token>, space_pending: &mut bool| {
        if std::mem::take(space_pending)
            && let Some(previous) = tokens.last_mut()
        {
            previous.space_after = true;
        }
    };

    for inline in content {
        match inline {
            CarbonInline::Text(text) | CarbonInline::Status(text, _) => {
                let status = match inline {
                    CarbonInline::Status(_, status) => Some(*status),
                    _ => None,
                };
                // A colour change starts a new word, as a term does.
                if status != word_status {
                    flush(&mut tokens, &mut word, word_status);
                    word_status = status;
                }
                for character in text.chars() {
                    if character.is_whitespace() {
                        flush(&mut tokens, &mut word, word_status);
                        space_pending = true;
                        continue;
                    }
                    if word.is_none() {
                        start_token(&mut tokens, &mut space_pending);
                    }
                    word.get_or_insert_with(String::new).push(character);
                }
            }
            CarbonInline::Term(term) => {
                flush(&mut tokens, &mut word, word_status);
                start_token(&mut tokens, &mut space_pending);
                tokens.push(Token {
                    word: term.label.to_owned(),
                    term: Some(*term),
                    redacted: false,
                    status: None,
                    space_after: false,
                });
            }
            CarbonInline::Redacted(text) => {
                // Each censored word is its own bar; punctuation next to it is
                // not joined into the bar.
                flush(&mut tokens, &mut word, word_status);
                for (index, part) in redact(text).split_whitespace().enumerate() {
                    let leading_space = index > 0 || text.starts_with(char::is_whitespace);
                    space_pending |= leading_space;
                    start_token(&mut tokens, &mut space_pending);
                    tokens.push(Token {
                        word: part.to_owned(),
                        term: None,
                        redacted: true,
                        status: None,
                        space_after: false,
                    });
                }
                space_pending |= text.ends_with(char::is_whitespace);
            }
        }
    }
    flush(&mut tokens, &mut word, word_status);

    if max_slots > 0 && tokens.len() > max_slots {
        let overflow = tokens.split_off(max_slots - 1);
        let mut joined = String::new();
        for token in &overflow {
            joined.push_str(&token.word);
            if token.space_after {
                joined.push(' ');
            }
        }
        tokens.push(Token {
            word: joined.trim_end().to_owned(),
            term: None,
            redacted: false,
            status: None,
            space_after: false,
        });
    }
    tokens
}

type SlotFilter = (With<RichSlot>, Without<RichWord>, Without<RichIcon>);
type WordFilter = (With<RichWord>, Without<RichSlot>, Without<RichIcon>);
type IconFilter = (With<RichIcon>, Without<RichSlot>, Without<RichWord>);

/// Fills each changed rich line's word slots from its `CarbonRichText`.
pub(crate) fn project_rich_text(
    mut commands: Commands,
    theme: Res<CarbonTheme>,
    lines: Query<(&CarbonRichText, &CarbonRichStyle, &Children), Changed<CarbonRichText>>,
    mut slots: Query<
        (
            Entity,
            &RichSlot,
            &mut Node,
            &mut CarbonReferenceTrigger,
            &mut ReferenceLink,
            Has<EntityCursor>,
            &Children,
        ),
        SlotFilter,
    >,
    mut words: Query<(&mut Node, &mut Text, &mut TextColor, &mut BackgroundColor), WordFilter>,
    mut icons: Query<(&mut Node, &mut ImageNode), IconFilter>,
) {
    for (content, style, children) in &lines {
        let tokens = tokenize(&content.0, children.len());
        for child in children {
            let Ok((entity, slot, mut slot_node, mut trigger, mut link, has_cursor, parts)) =
                slots.get_mut(*child)
            else {
                continue;
            };
            let token = tokens.get(slot.0);
            let term = token.and_then(|token| token.term);
            let icon = term.and_then(|term| term.icon);

            let display = if token.is_some() {
                Display::Flex
            } else {
                Display::None
            };
            let spacing = token
                .filter(|token| token.space_after)
                .map_or(0.0, |_| style.font_size * WORD_SPACING_EM);
            let margin = UiRect::right(px(spacing));
            if slot_node.display != display || slot_node.margin != margin {
                slot_node.display = display;
                slot_node.margin = margin;
            }
            let reference = term.and_then(|term| term.reference);
            if style.links {
                trigger.set_if_neq(CarbonReferenceTrigger(None));
                link.set_if_neq(ReferenceLink(reference));
            } else {
                trigger.set_if_neq(CarbonReferenceTrigger(reference.copied()));
                link.set_if_neq(ReferenceLink(None));
            }
            // Terms with an entry are clickable (pin or navigate); plain words
            // keep their container's cursor, such as a toast's pointer.
            match (reference.is_some(), has_cursor) {
                (true, false) => {
                    commands
                        .entity(entity)
                        .insert(EntityCursor::System(SystemCursorIcon::Pointer));
                }
                (false, true) => {
                    commands.entity(entity).remove::<EntityCursor>();
                }
                _ => {}
            }

            let redacted = token.is_some_and(|token| token.redacted);
            let status = token.and_then(|token| token.status);
            let color = match (term, status) {
                (Some(term), _) => theme.highlight(term.highlight),
                (None, Some(status)) => theme.status_color(status),
                (None, None) => theme.text_tone(style.tone),
            };
            // A redacted word keeps its width but shows only the bar.
            let (text_tone, bar) = if redacted {
                (Color::NONE, theme.line_strong)
            } else {
                (color, Color::NONE)
            };
            for part in parts {
                if let Ok((mut node, mut text, mut text_color, mut background)) =
                    words.get_mut(*part)
                {
                    background.set_if_neq(BackgroundColor(bar));
                    let word = token.filter(|_| icon.is_none()).map(|token| &token.word);
                    set_display(&mut node, word.is_some());
                    let word = word.map_or("", String::as_str);
                    if text.0 != word {
                        text.0 = word.to_owned();
                    }
                    text_color.set_if_neq(TextColor(text_tone));
                } else if let Ok((mut node, mut image)) = icons.get_mut(*part) {
                    set_display(&mut node, icon.is_some());
                    if let Some(icon) = icon {
                        let rect = Some(icon.atlas_rect());
                        if image.rect != rect || image.color != color {
                            image.rect = rect;
                            image.color = color;
                        }
                    }
                }
            }
        }
    }
}

fn set_display(node: &mut Node, shown: bool) {
    let display = if shown { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
}
