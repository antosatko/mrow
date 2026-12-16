//! The strings database: every player-facing text by key, per language.
//!
//! A language is one JSON file. Nested objects give dotted keys
//! (`{"notice": {"sold": "…"}}` is `notice.sold`), and a value is a string or
//! a list of strings (paragraphs, table rows). Keys starting with `$` are file
//! metadata: `$language` is the language's own name, `$schema` points editors
//! at the JSON schema. Strings are rich-text markup (see `markup`).
//!
//! Lookups use the selected language and fall back to the base language
//! (English) key by key, so a partial translation still shows every string.
//! Carbon's own labels (`carbon.*`) have built-in English defaults after that.
//! A key missing everywhere shows as the key itself. That makes missing keys
//! easy to spot, and lets code that has no strings database (the showcase
//! example) pass plain text wherever a key is expected.
//!
//! Every label parameter of a Carbon widget (`action_button`, `section_header`,
//! window titles, tips, …) is such a key: the widget tags its `Text` with
//! `CarbonText(key)` and `project_localized_text` fills it, again whenever the
//! language changes. The game's `assets/strings/README.md` documents
//! authoring.

use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;

use crate::{
    CarbonInline, CarbonReveal, CarbonRichText,
    markup::{CarbonReferenceIndex, Markup, MarkupContext},
};

/// One value in a strings file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StringValue {
    Text(String),
    List(Vec<String>),
}

/// One language: its id (the file name without `.json`), display name, and
/// strings by dotted key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StringTable {
    pub id: String,
    pub name: String,
    pub values: BTreeMap<String, StringValue>,
}

impl StringTable {
    /// Parses a strings file. `id` names the language, normally the file stem.
    pub fn from_json(id: &str, source: &str) -> Result<Self, String> {
        let root: serde_json::Value =
            serde_json::from_str(source).map_err(|error| format!("{id}.json: {error}"))?;
        let serde_json::Value::Object(root) = root else {
            return Err(format!("{id}.json: the top level must be an object"));
        };
        let mut table = Self {
            id: id.to_owned(),
            name: id.to_owned(),
            values: BTreeMap::new(),
        };
        for (key, value) in &root {
            if key == "$language" {
                if let Some(name) = value.as_str() {
                    table.name = name.to_owned();
                }
                continue;
            }
            if key.starts_with('$') {
                continue;
            }
            flatten(key, value, &mut table.values)
                .map_err(|error| format!("{id}.json: {error}"))?;
        }
        Ok(table)
    }
}

fn flatten(
    key: &str,
    value: &serde_json::Value,
    values: &mut BTreeMap<String, StringValue>,
) -> Result<(), String> {
    use serde_json::Value;
    match value {
        Value::String(text) => {
            values.insert(key.to_owned(), StringValue::Text(text.clone()));
        }
        Value::Array(items) => {
            let list = items
                .iter()
                .map(|item| item.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| format!("{key}: a list may only hold strings"))?;
            values.insert(key.to_owned(), StringValue::List(list));
        }
        Value::Object(children) => {
            for (child, value) in children {
                flatten(&format!("{key}.{child}"), value, values)?;
            }
        }
        _ => return Err(format!("{key}: values are strings, lists, or objects")),
    }
    Ok(())
}

/// The loaded languages and the selected one. Read text through `text`,
/// `list`, and `rich`; changing `select` marks the resource changed so
/// projections can refresh.
#[derive(Resource, Debug, Default)]
pub struct CarbonStrings {
    /// The fallback language every key must exist in.
    base: StringTable,
    /// Other languages by id.
    translations: HashMap<String, StringTable>,
    /// Selected language id; the base language when it is not a translation.
    selected: String,
    /// Arguments every string can use (`set_shared`).
    shared: Vec<(String, CarbonInline)>,
}

impl CarbonStrings {
    pub fn new(base: StringTable) -> Self {
        Self {
            selected: base.id.clone(),
            base,
            translations: HashMap::new(),
            shared: Vec::new(),
        }
    }

    /// Adds a translation, keeping only strings that still fit the base
    /// language: the key exists there (or among Carbon's defaults) and the
    /// string takes the same arguments. English is edited first and
    /// translations catch up, so a stale string falls back to English rather
    /// than showing a wrong or missing argument. Returns the dropped keys.
    pub fn add_translation(&mut self, mut table: StringTable) -> Vec<String> {
        let mut dropped = Vec::new();
        table.values.retain(|key, value| {
            let base = self.base.values.get(key).cloned().or_else(|| {
                CARBON_DEFAULTS
                    .iter()
                    .find(|(default, _)| default == key)
                    .map(|(_, text)| StringValue::Text((*text).to_owned()))
            });
            let fits = base.is_some_and(|base| arguments(&base) == arguments(value));
            if !fits {
                dropped.push(key.clone());
            }
            fits
        });
        self.translations.insert(table.id.clone(), table);
        dropped
    }

    pub fn base(&self) -> &StringTable {
        &self.base
    }

    pub fn translations(&self) -> impl Iterator<Item = &StringTable> {
        self.translations.values()
    }

    /// Language ids and names, the base language first, then by id.
    pub fn languages(&self) -> Vec<(&str, &str)> {
        let mut others: Vec<_> = self
            .translations
            .values()
            .map(|table| (table.id.as_str(), table.name.as_str()))
            .collect();
        others.sort_unstable();
        std::iter::once((self.base.id.as_str(), self.base.name.as_str()))
            .chain(others)
            .collect()
    }

    pub fn selected(&self) -> &str {
        &self.selected
    }

    /// Selects a language by id; unknown ids select the base language.
    pub fn select(&mut self, id: &str) {
        let id = if self.translations.contains_key(id) {
            id
        } else {
            self.base.id.as_str()
        };
        if self.selected != id {
            self.selected = id.to_owned();
        }
    }

    /// Sets an argument every string can use, such as `{key-interact}` for
    /// the key bound to an action, so help text follows rebinding. Arguments
    /// passed to `plain` or `rich` take precedence. Projections re-run when
    /// `CarbonStrings` changes, so set a value only when it differs
    /// (`shared`).
    pub fn set_shared(&mut self, name: &str, value: CarbonInline) {
        match self.shared.iter_mut().find(|(arg, _)| arg == name) {
            Some((_, current)) => *current = value,
            None => self.shared.push((name.to_owned(), value)),
        }
    }

    /// The value of a shared argument, if set.
    pub fn shared(&self, name: &str) -> Option<&CarbonInline> {
        self.shared
            .iter()
            .find(|(arg, _)| arg == name)
            .map(|(_, value)| value)
    }

    /// Every shared argument, for rendering markup outside `plain` and
    /// `rich`.
    pub fn shared_arguments(&self) -> &[(String, CarbonInline)] {
        &self.shared
    }

    fn value(&self, key: &str) -> Option<&StringValue> {
        self.translations
            .get(&self.selected)
            .and_then(|table| table.values.get(key))
            .or_else(|| self.base.values.get(key))
    }

    /// The text at `key`, or `None` when no language (and no Carbon default)
    /// has it.
    pub fn get(&self, key: &str) -> Option<String> {
        match self.value(key) {
            Some(StringValue::Text(text)) => Some(text.clone()),
            Some(StringValue::List(list)) => Some(list.join("\n\n")),
            None => carbon_default(key).map(str::to_owned),
        }
    }

    /// The text at `key`; a list is joined with blank lines. Missing keys
    /// return the key.
    pub fn text(&self, key: &str) -> String {
        self.get(key).unwrap_or_else(|| key.to_owned())
    }

    /// The text at `key` as plain text: markup is rendered and links become
    /// their labels. For labels that are not rich text.
    pub fn plain(&self, key: &str, args: &[(&str, CarbonInline)]) -> String {
        Markup::parse(&self.text(key))
            .render(&MarkupContext {
                index: &CarbonReferenceIndex::default(),
                reveal: &CarbonReveal::default(),
                args,
                shared: &self.shared,
            })
            .plain_text()
    }

    /// The list at `key`; a single string is a one-item list. Missing keys
    /// return an empty list.
    pub fn list(&self, key: &str) -> Vec<String> {
        match self.value(key) {
            Some(StringValue::Text(text)) => vec![text.clone()],
            Some(StringValue::List(list)) => list.clone(),
            None => Vec::new(),
        }
    }

    /// The markup at `key`, rendered as rich text.
    pub fn rich(
        &self,
        key: &str,
        index: &CarbonReferenceIndex,
        reveal: &CarbonReveal,
        args: &[(&str, CarbonInline)],
    ) -> CarbonRichText {
        Markup::parse(&self.text(key)).render(&MarkupContext {
            index,
            reveal,
            args,
            shared: &self.shared,
        })
    }
}

/// The arguments a value's markup uses, sorted and without repeats.
fn arguments(value: &StringValue) -> Vec<String> {
    let texts: &[String] = match value {
        StringValue::Text(text) => std::slice::from_ref(text),
        StringValue::List(list) => list,
    };
    let mut args: Vec<String> = texts
        .iter()
        .flat_map(|text| Markup::parse(text).references().args)
        .collect();
    args.sort();
    args.dedup();
    args
}

/// English for Carbon's own labels, used when the strings database lacks
/// them. Translations override them like any other key.
pub const CARBON_DEFAULTS: &[(&str, &str)] = &[
    ("carbon.close", "Close"),
    ("carbon.related", "Related"),
    ("carbon.open_in_glossary", "Open in glossary"),
    ("carbon.unknown_title", "Unknown"),
    ("carbon.category.tip", "Tip"),
    ("carbon.category.guide", "Screen guide"),
    (
        "carbon.gear_slot",
        "Equipment slot. Drag an item here to wear it, or drag it back to the bag to take it off.",
    ),
];

fn carbon_default(key: &str) -> Option<&'static str> {
    CARBON_DEFAULTS
        .iter()
        .find(|(default, _)| *default == key)
        .map(|(_, text)| *text)
}

/// A `Text` filled from the strings database: the text at the key, rendered
/// as plain text, refreshed when the language changes. A key the database
/// lacks is shown as written. An empty key leaves the text to its owner.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarbonText(pub &'static str);

/// Shows a `CarbonText` in capitals. Small labels (eyebrows) are styled
/// this way; their strings are written in sentence case so translations do
/// not have to repeat the styling.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct CarbonUppercase;

/// Fills `CarbonText` nodes when they appear or the language changes.
pub(crate) fn project_localized_text(
    strings: Res<CarbonStrings>,
    mut texts: Query<(Ref<CarbonText>, &mut Text, Has<CarbonUppercase>)>,
) {
    let all = strings.is_changed();
    for (key, mut text, uppercase) in &mut texts {
        if key.0.is_empty() || !(all || key.is_changed()) {
            continue;
        }
        let mut value = strings.plain(key.0, &[]);
        if uppercase {
            value = value.to_uppercase();
        }
        if text.0 != value {
            text.0 = value;
        }
    }
}
