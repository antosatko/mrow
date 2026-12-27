//! Draws the maps of the premade races that ship with the game, and writes
//! down their lengths, medal times and heights, into
//! `assets/ui/races/`. Run it from the workspace after changing a race or how
//! worlds are generated; give race ids to draw only those:
//! `cargo run -p mrow-gameplay --profile quick --example race_maps [ID...]`

use std::path::Path;

use bevy::asset::RenderAssetUsages;
use mrow_gameplay::race::{CHALLENGES, picture, shipped, sketch};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    for race in CHALLENGES {
        if !wanted.is_empty() && !wanted.iter().any(|id| id == race.id) {
            continue;
        }
        let Some((pixels, facts)) = sketch(&race) else {
            println!("{}: no course", race.id);
            continue;
        };
        let path = Path::new("assets").join(shipped(&race));
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new("assets")))?;
        picture(pixels, RenderAssetUsages::MAIN_WORLD)
            .try_into_dynamic()?
            .to_rgb8()
            .save(&path)?;
        let (name, text) = facts.file(&race);
        std::fs::write(Path::new("assets").join(name), text)?;
        println!("{}: {}", race.id, path.display());
    }
    Ok(())
}
