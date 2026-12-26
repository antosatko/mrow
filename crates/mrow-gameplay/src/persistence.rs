//! Save-file serialization and loading: the world seed, where the car is,
//! the distance driven, the vehicle build and its durability, the gun with
//! the upgrades fitted into it, the stash of loose upgrades, which upgrade
//! crates have been taken, the utilities, the scrap and what it bought, the
//! weather, the game mode, and the rules chosen for the drive.

use std::io;

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    DriveRules, GameMode, Threat,
    car::{Car, CarDamage, CarTelemetry, heading},
    day::HOUR,
    deliveries::Deliveries,
    parts::CustomCar,
    pickups::FoundPickups,
    railways::{RaidSnapshot, SavedRaid},
    shops::{Scrap, SoldWares},
    swamp::Story,
    terrain::Terrain,
    transmitter::Transmitter,
    utilities::{Utilities, Utility, UtilitySlot},
    vehicle::{Stat, VehicleBuild, VehicleModel},
    visits::Visits,
    weapons::{Armory, Loadout, MountedTurret, TurretKind, Upgrade},
    weather::{CHOSEN, Weather, WeatherClock, WeatherKind},
};
use mrow_core::storage::Storage;

mod autosave;
mod slots;

pub(crate) use autosave::{Autosave, autosave, reset as reset_autosave};
pub use slots::{
    SaveAction, SaveRequest, SaveSlot, SaveSlots, SaveSummary, apply_save_request,
    refresh_save_slots,
};

/// Version 2 added the vehicle and durability; version 1 saves load with
/// the stock hatchback at full durability. Version 3 added the Energy and
/// Gunnery stats and the turret on each mount; older saves load those stats at the
/// model's lowest level and a stock machine gun on the roof. Version 4
/// added fitted upgrades, the stash, and taken crates; older saves have
/// none. Version 5 added the game mode; older saves are Standard.
/// Version 6 left one gun per car and added utilities, scrap and sold wares:
/// the second turret's upgrades in older saves go to the stash, and the rest
/// starts empty. Version 7 added the weather's clock; older saves start at
/// its beginning. Version 8 added the drive's rules; older saves have the
/// default ones. Version 9 made the day longer and added what forecast
/// stations change of the sky, dry gas stations, and guns left aside; older
/// saves keep their hour and have one gun. Version 10 added the armoured
/// train on its way and the pieces of the transmitter; in older saves the clocks that called one are whole
/// again. It also raised every level of the hatchback by one. Version 11 added
/// the parts and paint of the car; in older saves of a mode with parts it is
/// the stock one, whatever model and levels it had.
const SAVE_VERSION: u32 = 11;
/// Seconds of driving an hour took before version 9.
const OLD_HOUR: f32 = 120.0;
/// A car farther out than this (m) or a clock beyond this many seconds is
/// damage: the land and the weather could not be worked out there.
const FARTHEST: f32 = 500_000.0;
const LONGEST: f32 = 1.0e7;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SaveData {
    pub(crate) seed: u32,
    pub(crate) position: Vec3,
    pub(crate) yaw: f32,
    pub(crate) odometer: f32,
    pub(crate) build: VehicleBuild,
    /// Durability left, from 0 to 1.
    pub(crate) durability: f32,
    pub(crate) loadout: Loadout,
    pub(crate) armory: Armory,
    pub(crate) found: FoundPickups,
    pub(crate) utilities: Utilities,
    pub(crate) scrap: Scrap,
    pub(crate) sold: SoldWares,
    pub(crate) visits: Visits,
    /// The armoured train, if one is on its way.
    pub(crate) raid: Option<SavedRaid>,
    pub(crate) deliveries: Deliveries,
    pub(crate) transmitter: Transmitter,
    /// The ghost in the swamp.
    pub(crate) story: Story,
    pub(crate) weather: WeatherClock,
    pub(crate) mode: GameMode,
    pub(crate) rules: DriveRules,
    /// The name the player gave the save, if any (see `clean_save_name`).
    pub(crate) name: Option<String>,
}

/// The longest save name, in characters.
pub const MAX_SAVE_NAME_CHARS: usize = 32;

/// A save name as stored: one line, trimmed, at most `MAX_SAVE_NAME_CHARS`
/// characters. A blank name means none, so the slot shows its number again.
pub fn clean_save_name(raw: &str) -> Option<String> {
    let name: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_SAVE_NAME_CHARS)
        .collect();
    let name = name.trim_end().to_owned();
    (!name.is_empty()).then_some(name)
}

/// Everything a save records, read from the running game.
#[derive(SystemParam)]
pub(crate) struct GameSnapshot<'w, 's> {
    storage: Res<'w, Storage>,
    terrain: Res<'w, Terrain>,
    telemetry: Res<'w, CarTelemetry>,
    build: Res<'w, VehicleBuild>,
    damage: Res<'w, CarDamage>,
    loadout: Res<'w, Loadout>,
    armory: Res<'w, Armory>,
    found: Res<'w, FoundPickups>,
    utilities: Res<'w, Utilities>,
    scrap: Res<'w, Scrap>,
    sold: Res<'w, SoldWares>,
    visits: Res<'w, Visits>,
    raid: RaidSnapshot<'w, 's>,
    deliveries: Res<'w, Deliveries>,
    transmitter: Res<'w, Transmitter>,
    story: Res<'w, Story>,
    weather: Res<'w, Weather>,
    mode: Res<'w, GameMode>,
    rules: Res<'w, DriveRules>,
    car: Query<'w, 's, &'static Transform, With<Car>>,
}

impl GameSnapshot<'_, '_> {
    /// Whether the running game's mode can be saved at all.
    pub(crate) fn can_save(&self) -> bool {
        self.mode.saves()
    }

    pub(crate) fn save(&self, slot: SaveSlot) -> io::Result<()> {
        // Saving over a named slot keeps its name.
        let name = load_game(&self.storage, slot).and_then(|old| old.name);
        self.storage.write(slot.file(), &self.text(name)?)?;
        info!(
            "Saved the game ({slot:?}) to {}",
            self.storage.path(slot.file()).display()
        );
        Ok(())
    }

    /// The text of a save called `name`.
    pub(crate) fn text(&self, name: Option<String>) -> io::Result<String> {
        let Ok(car) = self.car.single() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "there is no car to save",
            ));
        };
        if !self.can_save() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "this mode has no saves",
            ));
        }
        // A wreck is never saved, so loading always gives a drivable car.
        if self.damage.wrecked() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the car is wrecked",
            ));
        }
        let save = SaveData {
            seed: self.terrain.seed,
            position: car.translation,
            yaw: heading(car.rotation),
            odometer: self.telemetry.odometer,
            build: *self.build,
            durability: self.damage.fraction(),
            loadout: self.loadout.clone(),
            armory: self.armory.clone(),
            found: self.found.clone(),
            utilities: self.utilities.clone(),
            scrap: *self.scrap,
            sold: self.sold.clone(),
            visits: self.visits.clone(),
            raid: self.raid.saved(),
            deliveries: self.deliveries.clone(),
            transmitter: self.transmitter.clone(),
            story: *self.story,
            weather: self.weather.clock,
            mode: *self.mode,
            rules: *self.rules,
            name,
        };
        if !save.position.is_finite() || !save.yaw.is_finite() || !save.odometer.is_finite() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "save contains non-finite car state",
            ));
        }
        Ok(serialize_save(&save))
    }
}

/// Whether there is an autosave (or a backup of one) to continue from.
pub fn has_saved_game(storage: &Storage) -> bool {
    load_game(storage, SaveSlot::Autosave).is_some()
}

/// Gives the save in `slot` a new name (or none). The file keeps its
/// modification time, so the slot still says when the game was saved.
pub(crate) fn rename_save(
    storage: &Storage,
    slot: SaveSlot,
    name: Option<String>,
) -> io::Result<()> {
    let Some(mut save) = load_game(storage, slot) else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the slot holds no game",
        ));
    };
    save.name = name;
    let saved_at = storage.modified(slot.file());
    storage.write(slot.file(), &serialize_save(&save))?;
    if let Some(time) = saved_at {
        storage.set_modified(slot.file(), time)?;
    }
    Ok(())
}

/// The game saved in `slot`, or its backup (the save before it) if the save
/// is missing or unreadable, as after a crash while saving.
pub(crate) fn load_game(storage: &Storage, slot: SaveSlot) -> Option<SaveData> {
    let file = slot.file();
    let path = storage.path(file);
    let parsed = |content: io::Result<Option<String>>, what: &str| match content {
        Ok(Some(content)) => {
            let save = parse_save(&content);
            if save.is_none() {
                warn!("{what} {} is malformed", path.display());
            }
            save
        }
        Ok(None) => None,
        Err(error) => {
            warn!("Could not read {what} {}: {error}", path.display());
            None
        }
    };
    parsed(storage.read(file), "save").or_else(|| {
        let backup = parsed(storage.read_backup(file), "backup of save");
        if backup.is_some() {
            warn!("Loaded the previous save instead");
        }
        backup
    })
}

fn serialize_save(save: &SaveData) -> String {
    let name = save
        .name
        .as_deref()
        .map_or_else(String::new, |name| format!("name {name}\n"));
    let levels = save.build.levels.map(|level| level.to_string()).join(" ");
    // The gun on the car is turret 0; the others are `gun`s after it, each
    // followed by its own upgrades.
    let mut turret = String::new();
    for (index, gun) in save.loadout.owned().enumerate() {
        turret.push_str(&match index {
            0 => format!("turret 0 {}\n", gun.kind.key()),
            _ => format!("gun {}\n", gun.kind.key()),
        });
        // Tree order, so every upgrade's socket exists when it loads.
        for walked in gun.build.walk() {
            if let Some(fitted) = &walked.node.fitted {
                let path: Vec<String> = walked.path.iter().map(u8::to_string).collect();
                turret.push_str(&format!(
                    "fit 0 {} {}\n",
                    path.join("."),
                    fitted.upgrade.key()
                ));
            }
        }
    }
    let mut utilities = String::new();
    for utility in save.utilities.owned() {
        utilities.push_str(&format!("utility {}\n", utility.key()));
    }
    for utility in UtilitySlot::ALL
        .map(|slot| save.utilities.fitted(slot))
        .into_iter()
        .flatten()
    {
        utilities.push_str(&format!("equip {}\n", utility.key()));
    }
    let custom = (save.build.custom)
        .map(|custom| custom.text())
        .unwrap_or_default();
    let sold: String = save
        .sold
        .0
        .iter()
        .map(|(x, z, ware)| format!("sold {x} {z} {ware}\n"))
        .collect();
    let mended: String = (save.visits.mended.iter())
        .map(|((x, z, shop), day)| format!("mended {x} {z} {shop} {day}\n"))
        .collect();
    let cleared: String = (save.visits.cleared.iter())
        .map(|((x, z), day)| format!("cleared {x} {z} {day}\n"))
        .collect();
    let laid: String = (save.visits.laid.iter())
        .map(|((x, z), night)| format!("laid {x} {z} {night}\n"))
        .collect();
    let stopped: String = (save.visits.stopped.iter())
        .map(|((x, z), day)| format!("stopped {x} {z} {day}\n"))
        .collect();
    let blown: String = (save.visits.blown.iter())
        .map(|((x, z), day)| format!("blown {x} {z} {day}\n"))
        .collect();
    let sacked: String = (save.visits.sacked.iter())
        .map(|((x, z), day)| format!("sacked {x} {z} {day}\n"))
        .collect();
    let rescued: String = (save.visits.rescued.iter())
        .map(|(x, z)| format!("rescued {x} {z}\n"))
        .collect();
    let rested: String = (save.visits.rested.iter())
        .map(|(x, z)| format!("rested {x} {z}\n"))
        .collect();
    let raid = (save.raid)
        .map(|raid| format!("raid {}\n", raid.text()))
        .unwrap_or_default();
    let chosen = (save.weather.chosen)
        .map(|(kind, end)| format!("chosen {} {end}\n", kind.key()))
        .unwrap_or_default();
    let stash: String = save
        .armory
        .stash
        .iter()
        .map(|upgrade| format!("stash {}\n", upgrade.key()))
        .collect();
    let found: String = save
        .found
        .0
        .iter()
        .map(|(x, z)| format!("found {x} {z}\n"))
        .collect();
    let mode = format!("mode {}\n", save.mode.key());
    let threat = format!("threat {}\n", save.rules.threat.key());
    let sky = save
        .rules
        .weather
        .map(|kind| format!("sky {}\n", kind.key()))
        .unwrap_or_default();
    format!(
        "version {SAVE_VERSION}\nseed {}\npos {} {} {}\nyaw {}\nodometer {}\nvehicle {} {levels}\n{custom}durability {}\n{mode}{threat}{sky}{turret}{stash}{found}{utilities}scrap {}\nweather {} {} {}\n{chosen}{sold}{mended}{blown}{cleared}{laid}{stopped}{sacked}{rescued}{rested}{raid}{}{}{}{name}",
        save.seed,
        save.position.x,
        save.position.y,
        save.position.z,
        save.yaw,
        save.odometer,
        save.build.model.key(),
        save.durability,
        save.scrap.0,
        save.weather.now,
        save.weather.heard,
        save.weather.skipped,
        save.deliveries.text(),
        save.transmitter.text(),
        save.story.text(),
    )
}

fn parse_save(content: &str) -> Option<SaveData> {
    let mut version = 1;
    let mut seed = None;
    let mut position = None;
    let mut yaw = 0.0;
    let mut odometer = 0.0;
    let mut name = None;
    let mut build = VehicleBuild::default();
    let mut custom: Option<CustomCar> = None;
    let mut durability = 1.0;
    let mut guns: Vec<MountedTurret> = Vec::new();
    let mut utilities = Utilities::default();
    let mut scrap = Scrap::default();
    let mut sold = SoldWares::default();
    let mut visits = Visits::default();
    let mut raid = None;
    let mut deliveries = Deliveries::default();
    let mut transmitter = Transmitter::default();
    let mut story = Story::default();
    let mut weather = WeatherClock::default();
    let mut armory = Armory::default();
    let mut found = FoundPickups::default();
    let mut mode = GameMode::default();
    let mut rules = DriveRules::default();

    for line in content.lines() {
        // A name is the rest of its line and may contain spaces.
        if let Some(raw) = line.strip_prefix("name ") {
            name = clean_save_name(raw);
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else {
            continue;
        };
        // What cannot be read is left out, unless nothing works without it.
        let mut read = || -> Option<()> {
            match key {
                "version" => version = parts.next()?.parse().ok()?,
                "seed" => seed = Some(parts.next()?.parse().ok()?),
                "pos" => {
                    let x = parse_finite(parts.next()?)?;
                    let y = parse_finite(parts.next()?)?;
                    let z = parse_finite(parts.next()?)?;
                    // Nowhere to be found: it starts over from the middle, with
                    // all it had.
                    let lost = x.abs() > FARTHEST || z.abs() > FARTHEST;
                    position = Some(if lost { Vec3::ZERO } else { Vec3::new(x, y, z) });
                }
                "yaw" => yaw = parse_finite(parts.next()?)?,
                "odometer" => odometer = parse_finite(parts.next()?)?.clamp(0.0, 1.0e9),
                "vehicle" => {
                    let model = VehicleModel::from_key(parts.next()?)?;
                    // Saves before version 3 have fewer stats; the rest start
                    // at the model's lowest level (`sanitized` raises them).
                    let mut levels = [1; Stat::ALL.len()];
                    for level in &mut levels {
                        match parts.next() {
                            Some(part) => *level = part.parse().ok()?,
                            None => break,
                        }
                    }
                    build = VehicleBuild {
                        model,
                        levels,
                        custom: None,
                    };
                }
                "part" | "paint" => {
                    let car = custom.get_or_insert_default();
                    car.parse(key, &mut parts)?;
                }
                "durability" => durability = parse_finite(parts.next()?)?.clamp(0.0, 1.0),
                "turret" => {
                    let mount: usize = parts.next()?.parse().ok()?;
                    let kind = TurretKind::from_key(parts.next()?)?;
                    if mount == 0 {
                        guns = vec![MountedTurret::new(kind)];
                    }
                }
                "gun" => guns.push(MountedTurret::new(TurretKind::from_key(parts.next()?)?)),
                "fit" => {
                    let mount: usize = parts.next()?.parse().ok()?;
                    let path: Vec<u8> = parts
                        .next()?
                        .split('.')
                        .map(str::parse)
                        .collect::<Result<_, _>>()
                        .ok()?;
                    // An upgrade this version does not know is dropped.
                    let Some(upgrade) = Upgrade::from_key(parts.next()?) else {
                        return Some(());
                    };
                    // An upgrade that no longer fits, or was on a second
                    // turret, goes back to the stash.
                    let fitted = mount == 0
                        && guns
                            .last_mut()
                            .is_some_and(|gun| gun.build.fit(gun.kind, &path, upgrade));
                    if !fitted {
                        armory.stash.push(upgrade);
                    }
                }
                "mode" => mode = GameMode::from_key(parts.next()?).unwrap_or_default(),
                "threat" => rules.threat = Threat::from_key(parts.next()?).unwrap_or_default(),
                "sky" => rules.weather = WeatherKind::from_key(parts.next()?),
                "stash" => armory.stash.extend(Upgrade::from_key(parts.next()?)),
                "found" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    found.0.insert((x, z));
                }
                // A utility this version does not know is dropped.
                "utility" => {
                    if let Some(utility) = Utility::from_key(parts.next()?) {
                        utilities.own(utility);
                    }
                }
                "equip" => {
                    if let Some(utility) = Utility::from_key(parts.next()?) {
                        utilities.fit(utility);
                    }
                }
                "scrap" => scrap.0 = parts.next()?.parse().ok()?,
                "weather" => {
                    weather.now = parse_finite(parts.next()?)?.clamp(0.0, LONGEST);
                    weather.heard = parse_finite(parts.next()?)?.clamp(-LONGEST, LONGEST);
                    weather.skipped = match parts.next() {
                        Some(skipped) => parse_finite(skipped)?.clamp(0.0, LONGEST),
                        // The hour then went by the old, shorter day.
                        None => weather.now / OLD_HOUR - weather.now / HOUR,
                    };
                }
                "chosen" => {
                    let kind = WeatherKind::from_key(parts.next()?);
                    let end = parse_finite(parts.next()?)?;
                    weather.chosen = kind.map(|kind| (kind, end));
                }
                "cleared" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.cleared.insert((x, z), parts.next()?.parse().ok()?);
                }
                "laid" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.laid.insert((x, z), parts.next()?.parse().ok()?);
                }
                "stopped" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.stopped.insert((x, z), parts.next()?.parse().ok()?);
                }
                "mast" => transmitter.parse_mast(&mut parts)?,
                "ally" => transmitter.parse_ally(&mut parts)?,
                "raid" => raid = Some(SavedRaid::parse(&mut parts)?),
                "sacked" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.sacked.insert((x, z), parts.next()?.parse().ok()?);
                }
                "rescued" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.rescued.insert((x, z));
                }
                "rested" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.rested.insert((x, z));
                }
                "ghost" | "grave" | "spared" | "errand" | "grudge" => {
                    story.parse(key, &mut parts)?;
                }
                "jobs" => deliveries.parse_jobs(&mut parts)?,
                "haul" => deliveries.parse_haul(&mut parts)?,
                "blown" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    visits.blown.insert((x, z), parts.next()?.parse().ok()?);
                }
                "mended" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    let shop = parts.next()?.parse().ok()?;
                    visits
                        .mended
                        .insert((x, z, shop), parts.next()?.parse().ok()?);
                }
                "sold" => {
                    let x = parts.next()?.parse().ok()?;
                    let z = parts.next()?.parse().ok()?;
                    let ware = parts.next()?.parse().ok()?;
                    sold.0.insert((x, z, ware));
                }
                _ => {}
            }
            Some(())
        };
        if read().is_none() {
            if matches!(key, "version" | "seed" | "pos") {
                return None;
            }
            warn!("Left out of the save, as it is damaged: {line}");
        }
    }
    if version > SAVE_VERSION {
        return None;
    }
    if version < 10 {
        visits.stopped.clear();
        if build.model == VehicleModel::Hatchback {
            build.levels = build.levels.map(|level| level.saturating_add(1));
        }
    }
    // Races are not saved; one here would start without its course.
    if !mode.saves() {
        mode = GameMode::default();
    }
    if version < 11 && mode.has_parts() {
        custom = Some(CustomCar::default());
    }
    build = match custom {
        Some(custom) => VehicleBuild::refitted(custom),
        None => build.sanitized(),
    };
    // The forecast runs through all the weather up to this end.
    if let Some((_, end)) = &mut weather.chosen {
        *end = end.min(weather.now + CHOSEN);
    }
    let loadout = if guns.is_empty() {
        Loadout::default()
    } else {
        Loadout {
            gun: guns.remove(0),
            spare: guns,
        }
    };
    Some(SaveData {
        seed: seed?,
        position: position?,
        yaw,
        odometer,
        build,
        durability,
        loadout,
        armory,
        found,
        utilities,
        scrap,
        sold,
        visits,
        raid,
        deliveries,
        transmitter,
        story,
        weather,
        mode,
        rules,
        name,
    })
}

fn parse_finite(value: &str) -> Option<f32> {
    let value = value.parse::<f32>().ok()?;
    value.is_finite().then_some(value)
}

#[cfg(test)]
mod tests;
