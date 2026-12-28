//! Where the game keeps the files it writes: the autosave, save slots,
//! keybinds, settings, and the selected language.
//!
//! The folders are chosen once at startup, never from the working directory,
//! so the game works however it is launched:
//!
//! 1. `MROW_DATA` (an environment variable) names one folder for
//!    everything, for development and tests. With `MROW_REPLAY` it is `run/`
//!    in the recorded drive that names.
//! 2. Portable mode: a file named `portable` next to the executable keeps
//!    everything in `user-data/` beside it, for a copy on a USB stick.
//! 3. Otherwise the per-user folders of the platform (`directories`): on
//!    Windows `%APPDATA%\Mrow\config` and `…\data`, on Linux
//!    `~/.config/mrow` and `~/.local/share/mrow`, on macOS
//!    `~/Library/Application Support/Mrow`.
//!
//! Settings (keybinds, language) go in the config folder, saves in
//! `saves/` under the data folder. Writes go to a temporary file that then
//! replaces the old one, and the previous version is kept as `.bak`, so a
//! crash while saving cannot leave a broken file.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use bevy::prelude::*;
use directories::ProjectDirs;

/// Environment variable naming the recorded drive to play.
const REPLAY_VARIABLE: &str = "MROW_REPLAY";
/// Environment variable that overrides the data folder.
const DATA_DIR_VARIABLE: &str = "MROW_DATA";
/// A file with this name next to the executable turns on portable mode.
const PORTABLE_MARKER: &str = "portable";
/// The folder portable mode keeps its files in, next to the executable.
const PORTABLE_FOLDER: &str = "user-data";

/// A file the game keeps between runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataFile {
    /// The autosave, written whenever the player leaves the game.
    QuickSave,
    /// Manual save slot `n` (from 1), written from the game menu.
    SaveSlot(u8),
    Keybinds,
    Language,
    /// Player settings (`PlayerSettings`), such as camera and UI scale.
    Settings,
    /// Best times in races.
    Records,
    /// Worlds the player's own races were run in.
    Worlds,
    /// The player's best run against the ghost, place by place.
    Shadow,
    /// How every car did in every race, a line each (`race/ledger.rs`).
    Drives,
    /// What the player has photographed for the journal.
    Journal,
    /// The last run's log, in the build for players.
    Log,
    /// The last run's performance report (`benchmark`).
    Benchmark,
    /// The last run's per-system heatmap page (`benchmark`).
    BenchmarkHeatmap,
}

/// How the data folders were chosen, for the startup log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageMode {
    Variable,
    Portable,
    User,
    /// No per-user folder could be found; the working directory is used.
    WorkingDirectory,
}

/// The folders the game writes to. Inserted before any plugin reads files.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct Storage {
    config: PathBuf,
    data: PathBuf,
    mode: StorageMode,
}

impl Storage {
    /// Everything in one folder, as with `MROW_DATA` or in tests.
    pub fn in_folder(folder: impl Into<PathBuf>) -> Self {
        let folder = folder.into();
        Self {
            config: folder.clone(),
            data: folder,
            mode: StorageMode::Variable,
        }
    }

    /// Chooses the folders as described in the module documentation.
    pub fn resolve() -> Self {
        if let Some(folder) = Self::replayed() {
            return Self::in_folder(folder.join("run"));
        }
        if let Some(folder) = env::var_os(DATA_DIR_VARIABLE).filter(|value| !value.is_empty()) {
            return Self::in_folder(folder);
        }
        let exe_dir = env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        if let Some(exe_dir) = exe_dir.filter(|dir| dir.join(PORTABLE_MARKER).exists()) {
            return Self {
                mode: StorageMode::Portable,
                ..Self::in_folder(exe_dir.join(PORTABLE_FOLDER))
            };
        }
        match ProjectDirs::from("", "", "Mrow") {
            Some(dirs) => Self {
                config: dirs.config_dir().to_path_buf(),
                data: dirs.data_dir().to_path_buf(),
                mode: StorageMode::User,
            },
            None => Self {
                mode: StorageMode::WorkingDirectory,
                ..Self::in_folder(".")
            },
        }
    }

    /// The recorded drive to play, from `MROW_REPLAY`. Such a run keeps its
    /// files in the recording, away from the player's own.
    pub fn replayed() -> Option<PathBuf> {
        let folder = env::var_os(REPLAY_VARIABLE).filter(|value| !value.is_empty())?;
        Some(folder.into())
    }

    /// Folder recorded drives are kept in (`replay.rs`).
    pub fn replays_folder(&self) -> PathBuf {
        self.data.join("replays")
    }

    pub fn mode(&self) -> StorageMode {
        self.mode
    }

    /// Folder the developer console's `map` command writes exports to.
    pub fn maps_folder(&self) -> PathBuf {
        self.data.join("maps")
    }

    /// Folder the pictures of the journal are kept in.
    pub fn journal_folder(&self) -> PathBuf {
        self.data.join("journal")
    }

    /// Folder the screenshot tour (`MROW_SHOTS`) saves its pictures in.
    pub fn screenshots_folder(&self) -> PathBuf {
        self.data.join("screenshots")
    }

    pub fn path(&self, file: DataFile) -> PathBuf {
        match file {
            DataFile::QuickSave => self.data.join("saves").join("quicksave.txt"),
            DataFile::SaveSlot(number) => {
                self.data.join("saves").join(format!("slot-{number}.txt"))
            }
            DataFile::Keybinds => self.config.join("keybinds.txt"),
            DataFile::Language => self.config.join("language.txt"),
            DataFile::Records => self.data.join("records.txt"),
            DataFile::Worlds => self.data.join("worlds.txt"),
            DataFile::Shadow => self.data.join("shadow.txt"),
            DataFile::Drives => self.data.join("drives.txt"),
            DataFile::Journal => self.data.join("journal.txt"),
            DataFile::Settings => self.config.join("settings.txt"),
            DataFile::Log => self.data.join("log.txt"),
            DataFile::Benchmark => self.data.join("benchmark.txt"),
            DataFile::BenchmarkHeatmap => self.data.join("benchmark-heatmap.html"),
        }
    }

    /// The file's contents, or `None` if it does not exist yet.
    pub fn read(&self, file: DataFile) -> io::Result<Option<String>> {
        read_optional(&self.path(file))
    }

    /// The previous version of the file, kept by `write`.
    pub fn read_backup(&self, file: DataFile) -> io::Result<Option<String>> {
        read_optional(&backup_path(&self.path(file)))
    }

    /// Replaces the file safely: the new contents go to a temporary file
    /// first, the old file becomes the backup, then the temporary file takes
    /// its place. A crash leaves either the old or the new file, plus the
    /// backup.
    pub fn write(&self, file: DataFile, contents: &str) -> io::Result<()> {
        let path = self.path(file);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, contents)?;
        if path.exists() {
            fs::copy(&path, backup_path(&path))?;
        }
        fs::rename(&temporary, &path)
    }

    /// Adds to the end of the file, for one that only grows.
    pub fn append(&self, file: DataFile, contents: &str) -> io::Result<()> {
        let path = self.path(file);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        io::Write::write_all(&mut file, contents.as_bytes())
    }

    /// Deletes the file and its backup, so nothing falls back to it. A file
    /// that does not exist is not an error.
    pub fn remove(&self, file: DataFile) -> io::Result<()> {
        let path = self.path(file);
        for path in [backup_path(&path), path] {
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }

    /// Sets when the file was last written, as when rewriting it should not
    /// count as saving it again.
    pub fn set_modified(&self, file: DataFile, time: std::time::SystemTime) -> io::Result<()> {
        fs::File::options()
            .write(true)
            .open(self.path(file))?
            .set_modified(time)
    }

    /// Keeps a file that cannot be read as `<name>.broken`, out of the way of
    /// what is written next.
    pub fn set_aside(&self, file: DataFile) {
        let path = self.path(file);
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".broken");
        if path.exists()
            && let Err(error) = fs::rename(&path, path.with_file_name(name))
        {
            warn!("Could not set {} aside: {error}", path.display());
        }
    }

    /// When the file was last written, if it exists.
    pub fn modified(&self, file: DataFile) -> Option<std::time::SystemTime> {
        fs::metadata(self.path(file))
            .and_then(|meta| meta.modified())
            .ok()
    }
}

fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    path.with_file_name(name)
}

/// Chooses the folders and logs where files are kept.
pub fn setup() -> Storage {
    let storage = Storage::resolve();
    if storage.mode() == StorageMode::WorkingDirectory {
        warn!("No per-user data folder found; keeping game files in the working directory");
    }
    info!(
        "Game files: {} ({:?})",
        storage.path(DataFile::QuickSave).display(),
        storage.mode()
    );
    storage
}
