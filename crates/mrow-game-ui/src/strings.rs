//! Loads the strings database (`assets/strings/`) into Carbon's
//! `CarbonStrings` and remembers the selected language.
//!
//! English (`en.json`) is the base language. It is compiled into the game, so
//! every string exists even without the assets folder; edit the file and
//! rebuild to change it. Other `*.json` files in `assets/strings/` are
//! translations, read at startup. See `assets/strings/README.md`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use bevy::prelude::*;
use mrow_ui::{CarbonDropdown, CarbonInline, CarbonReferenceIndex, CarbonStrings, StringTable};

use mrow_core::storage::{DataFile, Storage};
use mrow_gameplay::controls::{Binding, InputAction, PadInput, PadKind};

const ENGLISH_ID: &str = "en";
const ENGLISH_JSON: &str = include_str!("../../../assets/strings/en.json");
/// Translations, inside Bevy's asset folder.
const STRINGS_DIR: &str = "assets/strings";

/// The English strings. The file is checked by tests, so a parse error here
/// means it was edited without running them; the game then shows keys.
pub(super) fn english() -> StringTable {
    StringTable::from_json(ENGLISH_ID, ENGLISH_JSON).unwrap_or_else(|error| {
        error!("Could not read the built-in English strings: {error}");
        StringTable {
            id: ENGLISH_ID.to_owned(),
            name: "English".to_owned(),
            ..default()
        }
    })
}

/// The translations folder, found the way Bevy finds its asset folder (next
/// to the executable, or the crate root under `cargo run`), not from the
/// working directory.
fn strings_dir() -> PathBuf {
    bevy::asset::io::file::FileAssetReader::get_base_path().join(STRINGS_DIR)
}

pub(super) fn load_strings(
    mut strings: ResMut<CarbonStrings>,
    mut index: ResMut<CarbonReferenceIndex>,
    storage: Res<Storage>,
) {
    let mut loaded = CarbonStrings::new(english());
    for table in read_translations(&strings_dir()) {
        let id = table.id.clone();
        let dropped = loaded.add_translation(table);
        if !dropped.is_empty() {
            info!(
                "{id}: {} string(s) fall back to English until translated ({}); see tools/strings_diff.py",
                dropped.len(),
                dropped.join(", ")
            );
        }
    }
    match storage.read(DataFile::Language) {
        Ok(Some(id)) => loaded.select(id.trim()),
        Ok(None) => {}
        Err(error) => warn!(
            "Could not read {}: {error}",
            storage.path(DataFile::Language).display()
        ),
    }
    *strings = loaded;
    *index = crate::glossary::index();
}

/// Every `*.json` in `dir` except English and the schema. Unreadable files
/// are reported and skipped.
fn read_translations(dir: &Path) -> Vec<StringTable> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            warn!("Could not list translations in {}: {error}", dir.display());
            return Vec::new();
        }
    };
    let mut tables = Vec::new();
    for path in entries.filter_map(|entry| entry.ok().map(|entry| entry.path())) {
        let Some(id) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".json"))
        else {
            continue;
        };
        if id == ENGLISH_ID || id.ends_with(".schema") {
            continue;
        }
        match fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|source| StringTable::from_json(id, &source))
        {
            Ok(table) => tables.push(table),
            Err(error) => warn!("Skipping translation {}: {error}", path.display()),
        }
    }
    tables
}

/// Writes the selected language when the player changes it.
pub(super) fn save_language(strings: Res<CarbonStrings>, storage: Res<Storage>) {
    if !strings.is_changed() || strings.is_added() {
        return;
    }
    if let Err(error) = storage.write(DataFile::Language, strings.selected()) {
        warn!(
            "Could not write {}: {error}",
            storage.path(DataFile::Language).display()
        );
    }
}

/// Lists the languages, each in its own name, in the Language dropdown and
/// marks the selected one.
pub(super) fn language_dropdown_projection(
    strings: Res<CarbonStrings>,
    mut dropdowns: Query<&mut CarbonDropdown, With<crate::components::LanguageDropdown>>,
    added: Query<(), Added<crate::components::LanguageDropdown>>,
) {
    if !strings.is_changed() && added.is_empty() {
        return;
    }
    let languages = strings.languages();
    let next = CarbonDropdown {
        options: languages
            .iter()
            .map(|(_, name)| (*name).to_owned())
            .collect(),
        selected: languages
            .iter()
            .position(|(id, _)| *id == strings.selected()),
    };
    for mut dropdown in &mut dropdowns {
        dropdown.set_if_neq(next.clone());
    }
}

/// Strings key of an action's name in the keybinds menu and prompts.
pub(super) const fn action_key(action: InputAction) -> &'static str {
    match action {
        InputAction::Accelerate => "action.accelerate",
        InputAction::Brake => "action.brake",
        InputAction::SteerLeft => "action.steer-left",
        InputAction::SteerRight => "action.steer-right",
        InputAction::Handbrake => "action.handbrake",
        InputAction::ResetCar => "action.reset-car",
        InputAction::CameraView => "action.camera-view",
        InputAction::Freecam => "action.freecam",
        InputAction::FreecamDown => "action.freecam-down",
        InputAction::Aim => "action.aim",
        InputAction::FireMain => "action.fire-main",
        InputAction::SwitchGun => "action.switch-gun",
        InputAction::UseFront => "action.use-front",
        InputAction::UseSide => "action.use-side",
        InputAction::UseBack => "action.use-back",
        InputAction::Interact => "action.interact",
        InputAction::Accept => "action.accept",
        InputAction::Decline => "action.decline",
        InputAction::Navigate => "action.navigate",
        InputAction::TakePhoto => "action.take-photo",
        InputAction::Journal => "action.journal",
        InputAction::GunBuilding => "action.gun-building",
        InputAction::Console => "action.console",
        InputAction::Back => "action.back",
        InputAction::PreviousPage => "action.previous-page",
        InputAction::NextPage => "action.next-page",
        InputAction::Pause => "action.pause",
        InputAction::SaveAndQuit => "action.save-and-quit",
    }
}

/// An input's name: `binding.<kind>.<id>` from the strings database, or the
/// built-in label (letters, digits, and symbols need no translation).
pub(super) fn binding_label(strings: &CarbonStrings, binding: Binding) -> String {
    binding
        .id()
        .and_then(|(kind, id)| strings.get(&format!("binding.{kind}.{id}")))
        .unwrap_or_else(|| binding.label().to_owned())
}

/// The name of an input of a controller or wheel, from `binding.pad`.
pub(super) fn pad_label(strings: &CarbonStrings, kind: PadKind, input: PadInput) -> String {
    let (id, count) = input.id(kind);
    strings.plain(&format!("binding.pad.{id}"), &[("number", number(count))])
}

/// Selects the language at `index` in `CarbonStrings::languages` order, the
/// Language dropdown's order. An index past the end changes nothing.
pub(super) fn select_language_at(strings: &mut CarbonStrings, index: usize) {
    let Some(id) = strings
        .languages()
        .get(index)
        .map(|(id, _)| (*id).to_owned())
    else {
        return;
    };
    if strings.selected() != id {
        strings.select(&id);
    }
}

/// A number argument.
pub(super) fn number(value: impl std::fmt::Display) -> CarbonInline {
    CarbonInline::text(value.to_string())
}

#[cfg(test)]
mod tests {
    use mrow_ui::{Markup, StringValue};

    use super::*;

    /// Every string in a table as `(key, markup source)`.
    fn sources(table: &StringTable) -> Vec<(String, String)> {
        table
            .values
            .iter()
            .flat_map(|(key, value)| match value {
                StringValue::Text(text) => vec![(key.clone(), text.clone())],
                StringValue::List(list) => list
                    .iter()
                    .enumerate()
                    .map(|(index, text)| (format!("{key}[{index}]"), text.clone()))
                    .collect(),
            })
            .collect()
    }

    /// Markup problems, unknown link targets, and unknown gate keys.
    fn problems(table: &StringTable) -> Vec<String> {
        let index = crate::glossary::index();
        let mut problems = Vec::new();
        for (key, source) in sources(table) {
            let markup = Markup::parse(&source);
            problems.extend(
                markup
                    .problems
                    .iter()
                    .map(|problem| format!("{key}: {problem}")),
            );
            let references = markup.references();
            for link in references.links {
                if index.get(&link).is_none() {
                    problems.push(format!("{key}: no glossary term {link:?}"));
                }
            }
            for gate in references.gates {
                problems.push(format!("{key}: no world fact {gate:?}"));
            }
        }
        problems
    }

    #[test]
    fn english_strings_are_valid() {
        let table = StringTable::from_json(ENGLISH_ID, ENGLISH_JSON).unwrap();
        assert_eq!(problems(&table), Vec::<String>::new());
    }

    /// Every quoted literal in the UI sources that looks like a strings key
    /// (`menu.new_game`) in one of English's top-level groups.
    fn keys_in_sources(english: &StringTable) -> Vec<(String, String)> {
        let groups: Vec<&str> = english
            .values
            .keys()
            .filter_map(|key| key.split('.').next())
            .collect();
        let mut found = Vec::new();
        let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let source = fs::read_to_string(&path).unwrap();
                for literal in source.split('"').skip(1).step_by(2) {
                    let looks_like_key = literal.contains('.')
                        && literal.chars().all(|character| {
                            character.is_ascii_lowercase()
                                || character.is_ascii_digit()
                                || matches!(character, '.' | '_' | '-')
                        });
                    let group = literal.split('.').next().unwrap_or_default();
                    if looks_like_key && groups.contains(&group) {
                        found.push((path.display().to_string(), literal.to_owned()));
                    }
                }
            }
        }
        found
    }

    #[test]
    fn every_key_used_in_the_ui_has_english_text() {
        let english = english();
        // The journal puts the keys of its entries together.
        let entries = mrow_gameplay::journal::Subject::ALL
            .into_iter()
            .flat_map(|subject| ["name", "hint"].map(|part| (subject, part)))
            .map(|(subject, part)| {
                let key = format!("journal.subject.{}.{part}", subject.key());
                ("journal".to_owned(), key)
            });
        let missing: Vec<_> = (keys_in_sources(&english).into_iter())
            .chain(entries)
            .filter(|(_, key)| {
                // A localized entry's key is the prefix of its parts.
                let prefix = format!("{key}.");
                !english.values.contains_key(key)
                    && !english
                        .values
                        .keys()
                        .any(|known| known.starts_with(&prefix))
            })
            .collect();
        assert_eq!(missing, Vec::<(String, String)>::new());
    }
}
