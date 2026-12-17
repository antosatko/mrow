//! What the build for players needs in place of a console: a log file, also
//! for panics, and the executable's icon on the window.

use std::{fs, panic, sync::Mutex};

use bevy::{
    log::{BoxedLayer, tracing_subscriber::fmt},
    prelude::*,
};
use mrow_core::storage::{DataFile, Storage};

/// Writes the log to `log.txt` in the data folder, afresh for every run.
pub(super) fn log_file(_app: &mut App) -> Option<BoxedLayer> {
    let path = Storage::resolve().path(DataFile::Log);
    fs::create_dir_all(path.parent()?).ok()?;
    let file = fs::File::create(path).ok()?;
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        error!("{info}");
        default_hook(info);
    }));
    let layer = fmt::Layer::default()
        .with_ansi(false)
        .with_writer(Mutex::new(file));
    Some(Box::new(layer))
}

/// Windows shows a blank icon on a window that does not set one.
#[cfg(windows)]
pub(super) fn set_window_icon(
    window: Single<Entity, With<bevy::window::PrimaryWindow>>,
    // Windows belong to the main thread.
    _main_thread: bevy::ecs::system::NonSendMarker,
) {
    use winit::{
        platform::windows::{IconExtWindows, WindowExtWindows},
        window::Icon,
    };
    /// The number `build.rs` gives the icon.
    const ICON: u16 = 1;
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        let Some(window) = windows.get_window(*window) else {
            return;
        };
        match Icon::from_resource(ICON, None) {
            Ok(icon) => {
                window.set_window_icon(Some(icon.clone()));
                window.set_taskbar_icon(Some(icon));
            }
            Err(error) => warn!("Could not set the window's icon: {error}"),
        }
    });
}
