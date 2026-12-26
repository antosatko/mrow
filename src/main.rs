//! The game's binary: declares the root modules and starts the app.

// Players get no console window; their log goes to a file.
#![cfg_attr(not(feature = "tools"), windows_subsystem = "windows")]

mod app;

fn main() {
    app::run();
}
