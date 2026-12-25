//! The photo journal of Zen: `Journal`, the subjects the player has
//! photographed with their pictures, kept for the player rather than the save
//! in `journal.txt` (a subject's key a line) and `journal/<key>.jpg`.

mod recognise;
mod shot;
mod shutter;
mod subject;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
    tasks::{IoTaskPool, Task, block_on, poll_once},
    transform::TransformSystems,
};
use mrow_core::{
    state::AppState,
    storage::{DataFile, Storage},
};

use crate::{GameMode, GameplaySet};
pub use shutter::Shutter;
pub use subject::{Category, Subject};

/// What came of a photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoOutcome {
    /// It filled this entry, and `more` others.
    New { subject: Subject, more: u32 },
    /// It is the new picture of an entry already filled.
    Again(Subject),
    /// It shows nothing the journal has an entry for.
    Nothing,
    /// There is no picture.
    Failed,
}

/// The entries filled, with their pictures: `None` while one is loading, or
/// for good if its file is gone or damaged.
#[derive(Resource, Debug, Default)]
pub struct Journal(BTreeMap<Subject, Option<Handle<Image>>>);

impl Journal {
    pub fn has(&self, subject: Subject) -> bool {
        self.0.contains_key(&subject)
    }

    pub fn picture(&self, subject: Subject) -> Option<&Handle<Image>> {
        self.0.get(&subject)?.as_ref()
    }

    /// The entries that have a picture, so that a photo need not give them one.
    fn pictured(&self, album: &Album) -> BTreeSet<Subject> {
        // Until all are read, none counts as lost.
        let reading = !matches!(album, Album::Open);
        (self.0.iter())
            .filter(|(_, picture)| reading || picture.is_some())
            .map(|(subject, _)| *subject)
            .collect()
    }

    fn known(&self) -> BTreeSet<Subject> {
        self.0.keys().copied().collect()
    }

    /// Makes `picture` that of each of `subjects`, the main one first, and
    /// saves which entries are filled if there are new ones.
    fn enter(
        &mut self,
        storage: &Storage,
        subjects: &[Subject],
        picture: &Handle<Image>,
    ) -> PhotoOutcome {
        let mut new = Vec::new();
        for subject in subjects {
            if self.0.insert(*subject, Some(picture.clone())).is_none() {
                new.push(*subject);
            }
        }
        let Some(first) = new.first() else {
            return subjects.first().map_or(PhotoOutcome::Nothing, |subject| {
                PhotoOutcome::Again(*subject)
            });
        };
        if let Err(error) = storage.write(DataFile::Journal, &self.to_text()) {
            warn!("Could not save the journal: {error}");
        }
        PhotoOutcome::New {
            subject: *first,
            more: new.len() as u32 - 1,
        }
    }

    fn to_text(&self) -> String {
        self.0.keys().map(|it| format!("{}\n", it.key())).collect()
    }

    /// Lines that name no subject are left out.
    fn from_text(text: &str) -> Self {
        let subjects = text
            .lines()
            .filter_map(|line| Subject::from_key(line.trim()));
        Self(subjects.map(|subject| (subject, None)).collect())
    }
}

/// The pictures being read from their files, once a game wants them.
#[derive(Resource, Default)]
enum Album {
    #[default]
    Closed,
    Opening(Task<Vec<(Subject, Image)>>),
    Open,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Journal>()
        .init_resource::<Album>()
        .init_resource::<Shutter>()
        .add_systems(Startup, load)
        .add_systems(OnExit(AppState::InGame), Shutter::reset)
        .add_systems(
            Update,
            (
                shutter::press.in_set(GameplaySet::Input),
                (open_album, shutter::file)
                    .chain()
                    .in_set(GameplaySet::Simulation),
            )
                .run_if(in_state(AppState::InGame))
                .run_if(with_journal),
        )
        .add_systems(
            PostUpdate,
            shutter::expose
                .after(TransformSystems::Propagate)
                .run_if(in_state(AppState::InGame))
                .run_if(with_journal),
        );
}

fn with_journal(mode: Res<GameMode>) -> bool {
    mode.has_journal()
}

fn load(storage: Res<Storage>, mut journal: ResMut<Journal>) {
    let text = storage.read(DataFile::Journal).or_else(|error| {
        warn!("Could not read the journal, trying its backup: {error}");
        storage.read_backup(DataFile::Journal)
    });
    match text {
        Ok(text) => *journal = Journal::from_text(&text.unwrap_or_default()),
        Err(error) => warn!("Could not read the journal's backup: {error}"),
    }
}

/// Reads the pictures of the entries filled in earlier games.
fn open_album(
    mut album: ResMut<Album>,
    mut journal: ResMut<Journal>,
    mut images: ResMut<Assets<Image>>,
    storage: Res<Storage>,
) {
    match &mut *album {
        Album::Closed => {
            let (folder, known) = (storage.journal_folder(), journal.known());
            *album = Album::Opening(IoTaskPool::get().spawn(async move {
                (known.into_iter())
                    .filter_map(|subject| Some((subject, read_picture(&folder, subject)?)))
                    .collect()
            }));
        }
        Album::Opening(task) => {
            let Some(pictures) = block_on(poll_once(task)) else {
                return;
            };
            *album = Album::Open;
            for (subject, picture) in pictures {
                // A photo taken meanwhile is newer.
                if let Some(entry @ None) = journal.0.get_mut(&subject) {
                    *entry = Some(images.add(picture));
                }
            }
        }
        Album::Open => {}
    }
}

fn picture_file(folder: &Path, subject: Subject) -> PathBuf {
    folder.join(format!("{}.jpg", subject.key()))
}

fn read_picture(folder: &Path, subject: Subject) -> Option<Image> {
    let path = picture_file(folder, subject);
    let read = std::fs::read(&path).map_err(|error| error.to_string());
    let picture = read.and_then(|bytes| {
        Image::from_buffer(
            &bytes,
            ImageType::Extension("jpg"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::RENDER_WORLD,
        )
        .map_err(|error| error.to_string())
    });
    picture
        .inspect_err(|error| warn!("Could not read {}: {error}", path.display()))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Damage to the files must cost only what it hit.
    #[test]
    fn the_journal_survives_damage() {
        let journal = Journal::from_text("lodge\n%$#\n\nno-such-thing\ntrain\n");
        assert_eq!(journal.to_text(), "lodge\ntrain\n");

        let folder = std::env::temp_dir().join(format!("mrow-journal-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(picture_file(&folder, Subject::Lodge), b"not a picture").unwrap();
        assert!(read_picture(&folder, Subject::Lodge).is_none());
        assert!(read_picture(&folder, Subject::Train).is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
