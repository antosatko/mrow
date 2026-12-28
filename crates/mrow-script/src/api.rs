//! The methods scripts call, with JSON in and out: what there is, reading
//! the game's state, console lines, and scripts themselves. `call` runs any
//! of them, or any other remote method, for a WebAssembly script.

use avian3d::prelude::LinearVelocity;
use bevy::{platform::collections::HashMap, prelude::*};
use bevy_remote::{RemoteMethodSystemId, RemoteMethods};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameStartMode, Gathering, SaveSlot, Siege, Story, SwampEvent,
    audio::Score,
    bosses::BossFight,
    camera::{Freecam, GameplayCamera},
    car::{Car, CarDamage, CarTelemetry, heading},
    console::{ConsoleLog, ConsoleOutcome, TeleportHold, run_line},
    deliveries::Deliveries,
    race::{CHALLENGES, Race, RaceEntry, RacePick},
    settings::PlayerSettings,
    shops::Scrap,
    terrain::{Terrain, TerrainChunks, WATER_LEVEL},
    ui_stack::UiStack,
    vehicle::VehicleModel,
    weather::Weather,
};
use serde_json::{Value, json};

use crate::{events, keys, memory, pad, pilot, props, wasm};

pub type Answer = Result<Value, String>;

/// Chunks to each side of the car that must be there for the game to be ready:
/// the square that fits into the circle in view, but no more than a picture
/// from the car shows well.
fn land_needed(view_distance: f32) -> i32 {
    ((view_distance * std::f32::consts::FRAC_1_SQRT_2) as i32).min(4)
}

pub struct Method {
    pub name: &'static str,
    /// Its parameters, `?` marking those that can be left out, and what it
    /// does.
    pub help: &'static str,
    pub run: fn(&mut World, &Value) -> Answer,
}

const fn method(
    name: &'static str,
    help: &'static str,
    run: fn(&mut World, &Value) -> Answer,
) -> Method {
    Method { name, help, run }
}

pub static METHODS: &[Method] = &[
    method("mrow.help", "{} -> every method and its help", help),
    method(
        "mrow.state",
        "{} -> app state, ready, car, camera, weather, seed, boss",
        state,
    ),
    method(
        "mrow.play",
        "{} -> load the autosave, from the main menu or anew from a drive, with nothing left of any script",
        play,
    ),
    method(
        "mrow.race",
        "{id?, show?} -> start a race by its id, such as ring-road, or with show: true open the race screen on it; without one, how the race stands, or the ids",
        race,
    ),
    method(
        "mrow.do",
        "{line} -> run a console line, return its outcome",
        console_line,
    ),
    method(
        "mrow.log",
        "{} -> outcomes of the latest console lines",
        console_log,
    ),
    method(
        "mrow.ground",
        "{x, z} -> height, normal, water, biome, on_road there",
        ground,
    ),
    method(
        "mrow.drive",
        "{throttle?, brake?, steer?, handbrake?, seconds?} -> hold the controls; {} lets go",
        pilot::drive,
    ),
    method(
        "mrow.press",
        "{action, seconds?} -> press the key of an action, such as interact, fire-main or switch-gun",
        keys::press,
    ),
    method(
        "mrow.menu",
        "{key: tab|enter|escape|left|right|up|down} -> tap a key in a menu or window",
        keys::menu,
    ),
    method(
        "mrow.pad",
        "{button: a|b|x|y|up|down|left|right|lb|rb|lt|rt|start|select, seconds?} or {axis: left-x|left-y|right-x|right-y, value?, seconds?} -> use a controller; the game must listen to the player (player-input)",
        pad::pad,
    ),
    method(
        "mrow.focus",
        "{} -> the control that has focus in a menu or window, and all that can have it",
        pad::focus,
    ),
    method(
        "mrow.mouse",
        "{at: [x,y], button?: press|release, wheel?: lines} -> put the pointer there in the window, in logical pixels, and press or let go of the left button, or turn the wheel (down is negative)",
        keys::mouse,
    ),
    method(
        "mrow.look",
        "{by: [x,y]} -> move the mouse by that many pixels",
        keys::look,
    ),
    method(
        "mrow.hold",
        "{on} -> keep the car where it is, or let it go",
        pilot::hold,
    ),
    method(
        "mrow.push",
        "{by: [x,y,z], spin?: [x,y,z]} -> add to the car's velocity, m/s and rad/s",
        pilot::push,
    ),
    method(
        "mrow.hit",
        "{impact, enemy?, blast?, from?: degrees} -> strike the car, from 0 ahead, 90 right of it",
        pilot::hit,
    ),
    method(
        "mrow.place",
        "{at: [x,y,z], heading?} -> put the car exactly there, at rest; heading in degrees",
        pilot::place,
    ),
    method(
        "mrow.camera",
        "{offset: [forward,up,yaw,pitch]} from the car, or {at: [x,y,z], look: [x,y,z]}; {} lets go",
        pilot::camera,
    ),
    method(
        "mrow.shot",
        "{path} -> save the window as a PNG a few frames later",
        pilot::shot,
    ),
    method(
        "mrow.frames",
        "{reset?} -> frame times in ms since the last reset, and the graphics card's passes",
        pilot::frames,
    ),
    method(
        "mrow.memory",
        "{limit?} -> images and meshes in main memory by file, and what is on the graphics card by name, in MB",
        memory::memory,
    ),
    method(
        "mrow.near",
        "{radius?, at?, name?, limit?, components?} -> entities around the car or a point",
        props::near,
    ),
    method(
        "mrow.ray",
        "{from: [x,y,z], to: [x,y,z], car?} -> the first collider between; car: false looks through it",
        props::ray,
    ),
    method(
        "mrow.spawn",
        "{shape: box|ball|cylinder, size?, at, color?, body?: static|dynamic|none, mass?, turn?} or {model: path.glb, at, turn?, scale?} -> {id}",
        props::spawn,
    ),
    method(
        "mrow.move",
        "{id, at?, turn?, velocity?} -> move something spawned by mrow.spawn",
        props::shift,
    ),
    method(
        "mrow.despawn",
        "{id?} -> remove one thing spawned by mrow.spawn, or all",
        props::despawn,
    ),
    method(
        "mrow.script.load",
        "{path, name?} -> start a .wasm script, replacing the one of that name",
        wasm::load,
    ),
    method(
        "mrow.script.list",
        "{name?, after?} -> scripts, how each is doing, and its log from line `after`",
        wasm::list,
    ),
    method(
        "mrow.script.stop",
        "{name?} -> stop one script or all, removing what they spawned",
        wasm::stop,
    ),
    method(
        "mrow.reload",
        "{path} -> load an asset file again after it changed, such as props/crate.glb",
        reload,
    ),
    method(
        "mrow.events",
        "{after?} -> events from that number on, and the next number; mrow.events+watch streams them",
        events::events,
    ),
    method("mrow.quit", "{} -> close the game without saving", quit),
];

/// Runs a method by name for a script inside the game.
pub fn call(world: &mut World, name: &str, params: Value) -> Answer {
    if let Some(method) = METHODS.iter().find(|method| method.name == name) {
        return (method.run)(world, &params);
    }
    let found =
        (world.get_resource::<RemoteMethods>()).and_then(|methods| methods.get(name).copied());
    match found {
        Some(RemoteMethodSystemId::Instant(id)) => world
            .run_system_with(id, Some(params))
            .map_err(|error| error.to_string())?
            .map_err(|error| error.message),
        Some(RemoteMethodSystemId::Watching(_)) => {
            Err(format!("{name} cannot be watched from here"))
        }
        None => Err(format!("no method {name}; mrow.help lists them")),
    }
}

pub fn number(params: &Value, key: &str) -> Option<f32> {
    params.get(key)?.as_f64().map(|value| value as f32)
}

/// Three numbers under `key`; an error if there is something else.
pub fn vector(params: &Value, key: &str) -> Result<Option<Vec3>, String> {
    let Some(value) = params.get(key).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let numbers = numbers::<3>(value).ok_or_else(|| format!("{key} must be [x, y, z]"))?;
    Ok(Some(Vec3::from(numbers)))
}

/// Exactly `N` finite numbers.
pub fn numbers<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let numbers: Vec<f32> = (value.as_array()?.iter())
        .map(|number| number.as_f64().map(|number| number as f32))
        .collect::<Option<_>>()?;
    (numbers.iter().all(|number| number.is_finite()))
        .then(|| numbers.try_into().ok())
        .flatten()
}

pub fn need(params: &Value, key: &str) -> Result<Vec3, String> {
    vector(params, key)?.ok_or_else(|| format!("{key} is missing"))
}

/// Rounded, so answers stay short.
pub fn short(value: f32) -> Value {
    json!((f64::from(value) * 1000.0).round() / 1000.0)
}

pub fn list(value: Vec3) -> Value {
    Value::Array(value.to_array().map(short).to_vec())
}

fn help(_: &mut World, _: &Value) -> Answer {
    let lines = METHODS
        .iter()
        .map(|method| (method.name.to_owned(), json!(method.help)));
    Ok(Value::Object(lines.collect()))
}

pub fn in_game(world: &World) -> Result<(), String> {
    let state = world.resource::<State<AppState>>().get();
    match state {
        AppState::InGame => Ok(()),
        _ => Err(format!(
            "not in a drive but in {state:?}; mrow.play starts one"
        )),
    }
}

fn state(world: &mut World, _: &Value) -> Answer {
    let app = *world.resource::<State<AppState>>().get();
    let mut answer = json!({ "app": format!("{app:?}"), "ready": false });
    if app != AppState::InGame {
        return Ok(answer);
    }
    let Some((place, velocity)) = world
        .query_filtered::<(&Transform, &LinearVelocity), With<Car>>()
        .iter(world)
        .next()
        .map(|(place, velocity)| (*place, velocity.0))
    else {
        return Ok(answer);
    };
    let camera = (world.query_filtered::<&Transform, With<GameplayCamera>>())
        .iter(world)
        .next()
        .copied();
    let at = place.translation;
    let teleporting = world.resource::<TeleportHold>().waiting();
    let searching = world.resource::<ConsoleLog>().running.clone();
    let terrain = world.resource::<Terrain>();
    let telemetry = world.resource::<CarTelemetry>();
    let damage = world.resource::<CarDamage>();
    let weather = world.resource::<Weather>().look();
    let radius = land_needed(world.resource::<PlayerSettings>().graphics.view_distance);
    let land = world.resource::<TerrainChunks>().ready_around(at, radius);
    answer["ready"] = json!(!teleporting && searching.is_none() && land);
    answer["seed"] = json!(terrain.seed);
    answer["mode"] = json!(world.resource::<GameMode>().key());
    answer["paused"] = json!(!world.resource::<UiStack>().is_empty());
    answer["teleporting"] = json!(teleporting || searching.is_some());
    answer["seconds"] = short(world.resource::<Time>().elapsed_secs());
    answer["car"] = json!({
        "pos": list(at),
        "heading": short(heading(place.rotation).to_degrees()),
        "forward": list(*place.forward()),
        "up": list(*place.up()),
        "velocity": list(velocity),
        "kmh": short(velocity.length() * 3.6),
        "wheels_down": telemetry.grounded_wheels,
        "durability": short(damage.fraction()),
        "above_ground": short(at.y - terrain.height.height(at.x, at.z)),
        "biome": format!("{:?}", terrain.height.biomes.dominant(at.x, at.z)),
        "on_road": terrain.height.on_road(at.xz()),
    });
    if let Some((boss, left)) = world.resource::<BossFight>().0 {
        answer["boss"] = json!({"who": boss.key(), "left": short(left)});
    }
    if let Some(front) = world.resource::<Siege>().front() {
        answer["siege"] = json!({
            "wave": front.wave, "left": front.left, "hold": short(front.hold),
        });
    }
    let gathering = world.resource::<Gathering>();
    if let Some(spot) = gathering.spot() {
        answer["fireflies"] = json!({"at": list(spot), "drawn": short(gathering.drawn())});
    }
    let (event, story) = (world.resource::<SwampEvent>(), world.resource::<Story>());
    answer["music"] = json!(world.resource::<Score>().0.id());
    answer["ghost"] = json!({
        "act": event.act().key(),
        "line": event.line().map(|line| line.key()),
        "asks": event.asks(),
        "held": event.held().map(short),
        "prompt": format!("{:?}", event.prompt()),
        "errand": story.errand.map(|errand| json!({
            "at": list(errand.spot),
            "parts": format!("{:?}", errand.parts),
            "grudge": format!("{:?}", errand.grudge),
        })),
        "sites": (event.sites()).map(|sites| sites.map(list)),
        "ending": story.ending.map(|ending| format!("{ending:?}")),
        "blessed": event.blessed(),
    });
    if let Some(haul) = &world.resource::<Deliveries>().haul {
        answer["cargo"] = json!({
            "what": haul.job.cargo.key(), "whole": short(haul.whole),
            "to": [short(haul.job.to.x), short(haul.job.to.y)],
            "left": short(haul.left(at)), "pay": haul.pay(),
        });
    }
    answer["scrap"] = json!(world.resource::<Scrap>().0);
    answer["weather"] = json!({
        "cloud": short(weather.cloud), "rain": short(weather.rain), "haze": short(weather.haze),
    });
    if let Some(camera) = camera {
        answer["camera"] = json!({
            "pos": list(camera.translation),
            "forward": list(*camera.forward()),
            "free": world.resource::<Freecam>().flying(),
        });
    }
    Ok(answer)
}

fn play(world: &mut World, _: &Value) -> Answer {
    let state = *world.resource::<State<AppState>>().get();
    if !matches!(state, AppState::MainMenu | AppState::InGame) {
        return Err(format!(
            "the game is in {state:?}, not in the main menu or a drive"
        ));
    }
    wasm::stop(world, &json!({}))?;
    props::clear(world, |_| true);
    // The rest of what the console set goes with the drive.
    let usual = std::mem::take(&mut world.resource_mut::<Tuned>().0);
    for (name, value) in usual {
        run_line(world, &format!("tune {name} {value}"));
    }
    *world.resource_mut::<GameStartMode>() = GameStartMode::Load(SaveSlot::Autosave);
    world
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Loading);
    Ok(json!("loading"))
}

/// How far ahead on the course `standing` looks, for a script to steer to.
const AHEAD: f32 = 18.0;

/// Starts a race as its screen does, or tells how the one being run stands.
fn race(world: &mut World, params: &Value) -> Answer {
    let state = *world.resource::<State<AppState>>().get();
    let Some(id) = params.get("id").and_then(Value::as_str) else {
        if state != AppState::InGame || *world.resource::<GameMode>() != GameMode::Race {
            let ids: Vec<&str> = CHALLENGES.iter().map(|race| race.id).collect();
            return Ok(json!({ "ids": ids }));
        }
        return Ok(standing(world.resource::<Race>()));
    };
    if !matches!(
        state,
        AppState::MainMenu | AppState::RaceSelect | AppState::InGame
    ) {
        return Err(format!(
            "the game is in {state:?}, not in the main menu or a drive"
        ));
    }
    let challenge = (CHALLENGES.iter().find(|race| race.id == id))
        .ok_or_else(|| format!("no race {id}; mrow.race without an id lists them"))?;
    if let Some(car) = params.get("car").and_then(Value::as_str) {
        let model = VehicleModel::from_key(car).ok_or_else(|| format!("no car {car}"))?;
        world.resource_mut::<RacePick>().0 = model;
    }
    let show = params.get("show").and_then(Value::as_bool) == Some(true);
    world.resource_mut::<RaceEntry>().0 = *challenge;
    *world.resource_mut::<GameMode>() = GameMode::Race;
    *world.resource_mut::<GameStartMode>() = GameStartMode::NewGame;
    world.resource_mut::<NextState<AppState>>().set(if show {
        AppState::RaceSelect
    } else {
        AppState::Loading
    });
    Ok(json!(if show { "shown" } else { "loading" }))
}

fn standing(race: &Race) -> Value {
    let gate = race.next_gate();
    json!({
        "phase": format!("{:?}", race.phase),
        "clock": race.clock,
        "note": race.note.map(|note| format!("{note:?}")),
        "light": race.light_ahead(),
        "left": race.left,
        "cut": race.cut,
        "place": race.place,
        "field": race.field,
        "lap": race.lap(),
        "ahead": race.ahead(AHEAD).to_array(),
        "next": race.next,
        "gates": race.gates().len(),
        "gate": gate.map(|gate| gate.at.to_array()),
        "forward": gate.map(|gate| gate.forward.to_array()),
    })
}

fn outcome(line: &str, outcome: &ConsoleOutcome) -> Value {
    let failed = matches!(
        outcome,
        ConsoleOutcome::Error(_)
            | ConsoleOutcome::NoCar
            | ConsoleOutcome::NotFound(_)
            | ConsoleOutcome::MapBusy
            | ConsoleOutcome::NoEnemies
            | ConsoleOutcome::NotInRace
            | ConsoleOutcome::NoRaft
            | ConsoleOutcome::NoGathering
            | ConsoleOutcome::NoSwamp
            | ConsoleOutcome::NoTown
    );
    json!({ "ok": !failed, "line": line, "outcome": format!("{outcome:?}") })
}

/// The renderer's numbers scripts have changed, and what they were before:
/// unlike the rest, they outlast a drive.
#[derive(Resource, Default)]
pub struct Tuned(HashMap<String, f32>);

/// Remembers the numbers a `tune` line is about to change.
fn note_tuning(world: &mut World, line: &str) {
    let mut words = line.split([' ', ',']).filter(|word| !word.is_empty());
    if words.next() != Some("tune") || words.next().is_none() {
        return;
    }
    let Some(ConsoleOutcome::Tuned(numbers)) = run_line(world, "tune") else {
        return;
    };
    let mut tuned = world.resource_mut::<Tuned>();
    for (name, value) in numbers
        .into_iter()
        .filter(|(name, _)| line.contains(name.as_str()))
    {
        tuned.0.entry(name).or_insert(value);
    }
}

fn console_line(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let line = params
        .get("line")
        .and_then(Value::as_str)
        .ok_or("line is missing")?;
    note_tuning(world, line);
    let answer = run_line(world, line).map(|outcome_| outcome(line, &outcome_));
    Ok(answer.unwrap_or_else(|| json!({ "ok": true, "line": line })))
}

fn console_log(world: &mut World, _: &Value) -> Answer {
    let log = world.resource::<ConsoleLog>();
    let entries: Vec<_> = log
        .entries
        .iter()
        .map(|(line, entry)| outcome(line, entry))
        .collect();
    Ok(json!({ "entries": entries, "running": log.running }))
}

fn ground(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let (Some(x), Some(z)) = (number(params, "x"), number(params, "z")) else {
        return Err("x and z must be numbers".into());
    };
    let land = &world.resource::<Terrain>().height;
    let point = Vec2::new(x, z);
    let height = land.height(x, z);
    let water = land.water_surface(point).max(WATER_LEVEL);
    Ok(json!({
        "height": short(height),
        "normal": list(land.normal(x, z, 0.5)),
        "water": (water > height).then(|| short(water)),
        "biome": format!("{:?}", land.biomes.dominant(x, z)),
        "on_road": land.on_road(point),
    }))
}

fn reload(world: &mut World, params: &Value) -> Answer {
    let path = params
        .get("path")
        .and_then(Value::as_str)
        .ok_or("path is missing")?;
    world.resource::<AssetServer>().reload(path.to_owned());
    Ok(Value::Null)
}

fn quit(world: &mut World, _: &Value) -> Answer {
    world.write_message(AppExit::Success);
    Ok(json!("closing"))
}
