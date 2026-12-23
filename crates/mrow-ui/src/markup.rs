//! Rich text in textual form. Authors write strings such as
//!
//! ```text
//! Over [capacity] you cannot use {censor exceeded-capacity: [portals](portals)}.
//! Bought 1 {good} for {price} {gold}.
//! ```
//!
//! and `Markup::parse` turns them into nodes that render to `CarbonRichText`.
//! The full syntax, with examples, is documented in `assets/strings/README.md`
//! of the game; in short:
//!
//! | Syntax | Meaning |
//! | --- | --- |
//! | `[label](id)` | Link to the reference entry `id`, shown as `label` |
//! | `[label]` | Link whose id is the label in lower case, spaces as `-` |
//! | `{name}` | Argument supplied by code (a number, or a term or icon) |
//! | `{censor key: text}` | `text` drawn as redaction bars until `key` is known |
//! | `{hide key: text}` | `text` left out until `key` is known |
//! | `{good: text}` `{bad: text}` | `text` in the colour of a gain or a cost |
//! | `{em: text}` | `text` brighter than its line, for a figure or a name |
//! | `{{` `}}` `[[` `]]` | A literal brace or bracket |
//!
//! Parsing never fails: malformed markup is kept as literal text and
//! reported by `Markup::problems`, which tests use to validate string files.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    CarbonHighlight, CarbonInline, CarbonReference, CarbonReveal, CarbonRichText, CarbonStatus,
    CarbonTerm,
};

/// What a gate does with its content until its key is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateKind {
    Censor,
    Hide,
}

/// How a toned piece of text stands out from its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Bad,
    Emphasis,
}

/// A parsed piece of markup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkupNode {
    Text(String),
    Link {
        label: String,
        id: String,
    },
    Arg(String),
    Gate {
        kind: GateKind,
        key: String,
        content: Vec<MarkupNode>,
    },
    Toned {
        tone: Tone,
        content: Vec<MarkupNode>,
    },
}

/// A parsed markup string.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Markup {
    pub nodes: Vec<MarkupNode>,
    /// Descriptions of malformed parts, kept as literal text.
    pub problems: Vec<String>,
}

/// Entries that markup links can name, by id. The game registers its
/// glossary here at startup.
#[derive(Resource, Debug, Default)]
pub struct CarbonReferenceIndex {
    pub entries: HashMap<&'static str, &'static CarbonReference>,
}

impl CarbonReferenceIndex {
    pub fn get(&self, id: &str) -> Option<&'static CarbonReference> {
        self.entries.get(id).copied()
    }
}

/// Everything rendering needs besides the markup itself.
#[derive(Clone, Copy)]
pub struct MarkupContext<'a> {
    pub index: &'a CarbonReferenceIndex,
    pub reveal: &'a CarbonReveal,
    /// Values for `{name}` arguments.
    pub args: &'a [(&'a str, CarbonInline)],
    /// Arguments every string can use, such as the key bound to an action
    /// (`CarbonStrings::set_shared`). `args` take precedence.
    pub shared: &'a [(String, CarbonInline)],
}

/// The id a `[label]` link without a target points at.
pub fn link_id(label: &str) -> String {
    label
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
}

impl Markup {
    pub fn parse(source: &str) -> Self {
        let mut parser = Parser {
            chars: source.chars().collect(),
            position: 0,
            problems: Vec::new(),
        };
        let nodes = parser.nodes(false);
        Self {
            nodes,
            problems: parser.problems,
        }
    }

    /// Renders the markup. Links to unknown ids and missing arguments render
    /// as plain text; links to entries the player does not know yet render as
    /// plain text too (see `CarbonReveal`).
    pub fn render(&self, context: &MarkupContext) -> CarbonRichText {
        let mut line = Vec::new();
        render_nodes(&self.nodes, context, false, &mut line);
        CarbonRichText(merge_text(line))
    }

    /// Link ids, argument names, and gate keys used, for validation.
    pub fn references(&self) -> MarkupReferences {
        let mut references = MarkupReferences::default();
        collect(&self.nodes, &mut references);
        references
    }
}

/// Names a markup string refers to.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MarkupReferences {
    pub links: Vec<String>,
    pub args: Vec<String>,
    pub gates: Vec<String>,
}

fn collect(nodes: &[MarkupNode], references: &mut MarkupReferences) {
    for node in nodes {
        match node {
            MarkupNode::Text(_) => {}
            MarkupNode::Link { id, .. } => references.links.push(id.clone()),
            MarkupNode::Arg(name) => references.args.push(name.clone()),
            MarkupNode::Gate { key, content, .. } => {
                references.gates.push(key.clone());
                collect(content, references);
            }
            MarkupNode::Toned { content, .. } => collect(content, references),
        }
    }
}

fn render_nodes(
    nodes: &[MarkupNode],
    context: &MarkupContext,
    redacted: bool,
    line: &mut Vec<CarbonInline>,
) {
    for node in nodes {
        match node {
            MarkupNode::Text(text) if redacted => line.push(CarbonInline::Redacted(text.clone())),
            MarkupNode::Text(text) => line.push(CarbonInline::text(text.clone())),
            MarkupNode::Link { label, .. } if redacted => {
                line.push(CarbonInline::Redacted(label.clone()));
            }
            MarkupNode::Link { label, id } => match context.index.get(id) {
                Some(entry) if context.reveal.knows_entry(entry) => {
                    line.push(CarbonInline::Term(CarbonTerm {
                        label: intern(label),
                        icon: None,
                        highlight: entry.highlight,
                        reference: Some(entry),
                    }));
                }
                _ => line.push(CarbonInline::text(label.clone())),
            },
            MarkupNode::Arg(name) => {
                let value = context
                    .args
                    .iter()
                    .find(|(arg, _)| arg == name)
                    .map(|(_, value)| value.clone())
                    .or_else(|| {
                        context
                            .shared
                            .iter()
                            .find(|(arg, _)| arg == name)
                            .map(|(_, value)| value.clone())
                    })
                    .unwrap_or_else(|| CarbonInline::text(format!("{{{name}}}")));
                if redacted {
                    let text = CarbonRichText(vec![value]).plain_text();
                    line.push(CarbonInline::Redacted(text));
                } else {
                    line.push(value);
                }
            }
            MarkupNode::Gate { kind, key, content } => {
                let known = context.reveal.knows(key);
                match kind {
                    GateKind::Censor => render_nodes(content, context, redacted || !known, line),
                    GateKind::Hide if known => render_nodes(content, context, redacted, line),
                    GateKind::Hide => {}
                }
            }
            MarkupNode::Toned { content, .. } if redacted => {
                render_nodes(content, context, true, line);
            }
            MarkupNode::Toned { tone, content } => {
                let mut inner = Vec::new();
                render_nodes(content, context, false, &mut inner);
                let text = CarbonRichText(inner).plain_text();
                line.push(match tone {
                    Tone::Good => CarbonInline::Status(text, CarbonStatus::Positive),
                    Tone::Bad => CarbonInline::Status(text, CarbonStatus::Danger),
                    Tone::Emphasis => CarbonInline::emphasis(&text),
                });
            }
        }
    }
}

/// Joins neighbouring plain text so a line has as few pieces as possible.
fn merge_text(line: Vec<CarbonInline>) -> Vec<CarbonInline> {
    let mut merged: Vec<CarbonInline> = Vec::with_capacity(line.len());
    for inline in line {
        match (merged.last_mut(), inline) {
            (Some(CarbonInline::Text(previous)), CarbonInline::Text(next)) => {
                previous.push_str(&next);
            }
            (Some(CarbonInline::Redacted(previous)), CarbonInline::Redacted(next)) => {
                previous.push_str(&next);
            }
            (_, inline) => merged.push(inline),
        }
    }
    merged.retain(|inline| !matches!(inline, CarbonInline::Text(text) if text.is_empty()));
    merged
}

/// A `&'static str` for a term label built at runtime, such as a
/// translated resource name; see `intern`.
pub fn intern_label(label: &str) -> &'static str {
    intern(label)
}

/// Term labels are `&'static str`. Labels come from a small, fixed set of
/// strings, so each distinct label is leaked once and reused.
pub(crate) fn intern(label: &str) -> &'static str {
    use std::sync::{Mutex, OnceLock};
    static LABELS: OnceLock<Mutex<std::collections::HashSet<&'static str>>> = OnceLock::new();
    let mut labels = LABELS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(existing) = labels.get(label) {
        return existing;
    }
    let leaked: &'static str = Box::leak(label.to_owned().into_boxed_str());
    labels.insert(leaked);
    leaked
}

struct Parser {
    chars: Vec<char>,
    position: usize,
    problems: Vec<String>,
}

impl Parser {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.position + offset).copied()
    }

    /// Nodes up to the end, or up to the `}` closing a gate when `in_gate`.
    fn nodes(&mut self, in_gate: bool) -> Vec<MarkupNode> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        while let Some(character) = self.peek(0) {
            match character {
                '{' | '[' | '}' | ']' if self.peek(1) == Some(character) => {
                    text.push(character);
                    self.position += 2;
                }
                '}' if in_gate => break,
                '{' => {
                    flush(&mut text, &mut nodes);
                    nodes.push(self.brace());
                }
                '[' => {
                    flush(&mut text, &mut nodes);
                    nodes.push(self.link());
                }
                _ => {
                    text.push(character);
                    self.position += 1;
                }
            }
        }
        flush(&mut text, &mut nodes);
        nodes
    }

    /// `{name}`, `{censor key: …}`, `{hide key: …}`, or a tone such as
    /// `{good: …}`.
    fn brace(&mut self) -> MarkupNode {
        let start = self.position;
        self.position += 1;
        let head: String = self.chars[self.position..]
            .iter()
            .take_while(|character| !matches!(character, '}' | ':' | '{' | '['))
            .collect();
        self.position += head.chars().count();
        match self.peek(0) {
            Some('}') => {
                self.position += 1;
                let name = head.trim();
                if is_name(name) {
                    MarkupNode::Arg(name.to_owned())
                } else {
                    self.literal(start, "an argument name must be letters, digits, - or _")
                }
            }
            Some(':') => {
                self.position += 1;
                let tone = match head.trim() {
                    "good" => Some(Tone::Good),
                    "bad" => Some(Tone::Bad),
                    "em" => Some(Tone::Emphasis),
                    _ => None,
                };
                if let Some(tone) = tone {
                    let content = self.gated();
                    return match content {
                        Some(content) => MarkupNode::Toned { tone, content },
                        None => self.literal(start, "a tone is missing its closing }"),
                    };
                }
                let mut words = head.split_whitespace();
                let kind = match words.next() {
                    Some("censor") => GateKind::Censor,
                    Some("hide") => GateKind::Hide,
                    _ => return self.literal(start, "a gate starts with censor or hide"),
                };
                let (Some(key), None) = (words.next(), words.next()) else {
                    return self.literal(start, "a gate names exactly one key before ':'");
                };
                let key = key.to_owned();
                match self.gated() {
                    Some(content) => MarkupNode::Gate { kind, key, content },
                    None => self.literal(start, "a gate is missing its closing }"),
                }
            }
            _ => self.literal(start, "unclosed {"),
        }
    }

    /// What stands after the colon of a gate or tone, up to its closing
    /// brace. `None` if there is none.
    fn gated(&mut self) -> Option<Vec<MarkupNode>> {
        // One space after the colon separates it from the content.
        if self.peek(0) == Some(' ') {
            self.position += 1;
        }
        let content = self.nodes(true);
        (self.peek(0) == Some('}')).then(|| {
            self.position += 1;
            content
        })
    }

    /// `[label]` or `[label](id)`.
    fn link(&mut self) -> MarkupNode {
        let start = self.position;
        self.position += 1;
        let label: String = self.chars[self.position..]
            .iter()
            .take_while(|character| !matches!(character, ']' | '[' | '{' | '}'))
            .collect();
        self.position += label.chars().count();
        if self.peek(0) != Some(']') || label.trim().is_empty() {
            return self.literal(start, "a link is [label] or [label](id)");
        }
        self.position += 1;
        let id = if self.peek(0) == Some('(') {
            let id: String = self.chars[self.position + 1..]
                .iter()
                .take_while(|character| **character != ')')
                .collect();
            if self.peek(id.chars().count() + 1) != Some(')') || !is_name(id.trim()) {
                return self.literal(start, "a link target is (id) with a plain id");
            }
            self.position += id.chars().count() + 2;
            id.trim().to_owned()
        } else {
            link_id(&label)
        };
        MarkupNode::Link { label, id }
    }

    /// Keeps the malformed markup from `start` up to here as text.
    fn literal(&mut self, start: usize, problem: &str) -> MarkupNode {
        let end = self.position.max(start + 1).min(self.chars.len());
        let text: String = self.chars[start..end].iter().collect();
        self.problems.push(format!("{problem}: {text:?}"));
        self.position = end;
        MarkupNode::Text(text)
    }
}

fn flush(text: &mut String, nodes: &mut Vec<MarkupNode>) {
    if !text.is_empty() {
        nodes.push(MarkupNode::Text(std::mem::take(text)));
    }
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '-' | '_' | '.'))
}
