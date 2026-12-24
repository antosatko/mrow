//! WebAssembly scripts: loading them, running their `run` in slices between
//! frames and their `update` and `fixed` every frame and physics step, and
//! the four functions they import (`docs/scripting/wasm.md`, "The interface").
//!
//! A script cannot reach the world itself. Asking for something suspends it;
//! the host, which has the world, answers and resumes it. `wait` leaves it
//! suspended until later.

use std::fmt;

use bevy::prelude::*;
use mrow_core::state::AppState;
use mrow_gameplay::GameplaySet;
use serde_json::{Value, json};
use wasmi::{
    Caller, Config, Engine, Error, Extern, ExternType, Linker, Memory, Module, Store, StoreLimits,
    StoreLimitsBuilder, TrapCode, TypedResumableCall, TypedResumableCallHostTrap,
    TypedResumableCallOutOfFuel, Val, errors::HostError,
};

use crate::{
    LastRequest, api,
    api::Answer,
    events::Events,
    props::{self, Running},
};

/// The version of the imports, which a script's `mrow_abi` must return.
const ABI: i32 = 1;
/// Roughly the instructions a script may run at a stretch. `run` goes on
/// next frame after that; the others are stopped as stuck.
const FUEL: u64 = 20_000_000;
const MEMORY: usize = 64 << 20;
/// Questions `run` may ask in one frame before the game goes on.
const ASKS: usize = 2_000;
/// Log lines kept of each script.
const LOG: usize = 1_000;

pub fn plugin(app: &mut App) {
    app.init_non_send::<Scripts>()
        .init_resource::<Running>()
        .add_systems(Update, update.after(GameplaySet::Simulation))
        .add_systems(FixedUpdate, fixed.run_if(in_state(AppState::InGame)));
}

#[derive(Default)]
struct Scripts(Vec<Script>);

/// What a script asked the host for.
#[derive(Clone, Debug)]
enum Ask {
    Call(Vec<u8>),
    Wait(f32),
}

impl fmt::Display for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a script asked for something: {self:?}")
    }
}

impl HostError for Ask {}

struct Host {
    limits: StoreLimits,
    /// The answer to the last call, until the script takes it.
    answer: Vec<u8>,
    log: Log,
}

/// A script's lines; `first` counts those already dropped.
#[derive(Default)]
struct Log {
    lines: Vec<String>,
    first: usize,
}

impl Log {
    fn push(&mut self, line: String) {
        self.lines.push(line);
        let excess = self.lines.len().saturating_sub(LOG);
        self.lines.drain(..excess);
        self.first += excess;
    }

    /// The number of the next line.
    fn end(&self) -> usize {
        self.first + self.lines.len()
    }

    fn since(&self, number: usize) -> &[String] {
        &self.lines[number.saturating_sub(self.first).min(self.lines.len())..]
    }
}

struct Script {
    name: String,
    store: Store<Host>,
    run: Run,
    update: Option<wasmi::TypedFunc<f32, ()>>,
    fixed: Option<wasmi::TypedFunc<f32, ()>>,
    error: Option<String>,
}

/// How far `run` has come.
enum Run {
    Ready(wasmi::TypedFunc<(), ()>),
    /// Until this many seconds of game time have gone by.
    Waiting(TypedResumableCallHostTrap<()>, f32),
    Slicing(TypedResumableCallOutOfFuel<()>),
    Done,
}

impl Script {
    fn load(name: &str, code: &[u8]) -> Result<Self, String> {
        let text = |error: Error| error.to_string();
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, code).map_err(text)?;
        let host = Host {
            limits: StoreLimitsBuilder::new().memory_size(MEMORY).build(),
            answer: Vec::new(),
            log: Log::default(),
        };
        let mut store = Store::new(&engine, host);
        store.limiter(|host| &mut host.limits);
        store.set_fuel(FUEL).map_err(text)?;
        let mut linker = Linker::new(&engine);
        imports(&mut linker).map_err(|error| error.to_string())?;
        refuse_others(&mut linker, &module).map_err(|error| error.to_string())?;
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(text)?;

        let abi = instance
            .get_typed_func::<(), i32>(&store, "mrow_abi")
            .map_err(|_| "it has no mrow_abi: use mrow::script!(run)")?;
        let version = abi.call(&mut store, ()).map_err(text)?;
        if version != ABI {
            return Err(format!("it is for interface {version}, the game has {ABI}"));
        }
        let run = instance.get_typed_func(&store, "mrow_run").ok();
        let update = instance.get_typed_func(&store, "mrow_update").ok();
        let fixed = instance.get_typed_func(&store, "mrow_fixed").ok();
        if run.is_none() && update.is_none() && fixed.is_none() {
            return Err("it has none of mrow_run, mrow_update, mrow_fixed".into());
        }
        Ok(Self {
            name: name.to_owned(),
            store,
            run: run.map_or(Run::Done, Run::Ready),
            update,
            fixed,
            error: None,
        })
    }

    fn state(&self) -> &'static str {
        match (&self.error, &self.run) {
            (Some(_), _) => "failed",
            (None, Run::Done) if self.update.is_none() && self.fixed.is_none() => "finished",
            (None, Run::Done) => "ticking",
            _ => "running",
        }
    }

    fn fail(&mut self, error: String) {
        error!("Script {}: {error}", self.name);
        self.store.data_mut().log.push(format!("ERROR: {error}"));
        self.error = Some(error);
        self.run = Run::Done;
    }

    /// Goes on with `run` until it waits, ends, or had its share of the
    /// frame.
    fn go_on(&mut self, world: &mut World, dt: f32) -> Result<(), Error> {
        self.store.set_fuel(FUEL)?;
        let mut call = match std::mem::replace(&mut self.run, Run::Done) {
            Run::Done => return Ok(()),
            Run::Ready(run) => run.call_resumable(&mut self.store, ())?,
            Run::Slicing(call) => call.resume(&mut self.store)?,
            Run::Waiting(call, left) if left > dt => {
                self.run = Run::Waiting(call, left - dt);
                return Ok(());
            }
            Run::Waiting(call, _) => call.resume(&mut self.store, &[])?,
        };
        for asked in 0.. {
            call = match call {
                TypedResumableCall::Finished(()) => return Ok(()),
                TypedResumableCall::OutOfFuel(call) => {
                    self.run = Run::Slicing(call);
                    return Ok(());
                }
                TypedResumableCall::HostTrap(call) => {
                    match call.host_error().downcast_ref::<Ask>().cloned() {
                        None => return Err(Error::new(call.host_error().to_string())),
                        Some(Ask::Wait(seconds)) => {
                            self.run = Run::Waiting(call, seconds);
                            return Ok(());
                        }
                        Some(Ask::Call(_)) if asked > ASKS => {
                            return Err(Error::new(format!(
                                "it called the game {ASKS} times in one frame: add wait(0.0)"
                            )));
                        }
                        Some(Ask::Call(question)) => {
                            let length = self.answer(world, &question);
                            call.resume(&mut self.store, &[Val::I32(length)])?
                        }
                    }
                }
            };
        }
        Ok(())
    }

    /// Runs `update` or `fixed`, which must end within the frame.
    fn tick(
        &mut self,
        world: &mut World,
        function: wasmi::TypedFunc<f32, ()>,
        dt: f32,
    ) -> Result<(), Error> {
        self.store.set_fuel(FUEL)?;
        let mut call = function.call_resumable(&mut self.store, dt)?;
        loop {
            call = match call {
                TypedResumableCall::Finished(()) => return Ok(()),
                TypedResumableCall::OutOfFuel(_) => {
                    return Err(Error::new(
                        "update or fixed took too long: is it stuck in a loop?",
                    ));
                }
                TypedResumableCall::HostTrap(call) => {
                    match call.host_error().downcast_ref::<Ask>().cloned() {
                        None => return Err(Error::new(call.host_error().to_string())),
                        Some(Ask::Wait(_)) => {
                            return Err(Error::new("only run can wait, not update or fixed"));
                        }
                        Some(Ask::Call(question)) => {
                            let length = self.answer(world, &question);
                            call.resume(&mut self.store, &[Val::I32(length)])?
                        }
                    }
                }
            };
        }
    }

    /// Carries out a call and keeps the answer; returns its length.
    fn answer(&mut self, world: &mut World, question: &[u8]) -> i32 {
        let answer = serde_json::from_slice::<Value>(question)
            .map_err(|error| format!("bad JSON: {error}"))
            .and_then(|question| {
                let method = (question.get("method").and_then(Value::as_str))
                    .ok_or("method is missing")?
                    .to_owned();
                let params = question.get("params").cloned().unwrap_or(json!({}));
                api::call(world, &method, params)
            });
        let answer = match answer {
            Ok(value) => json!({ "ok": value }),
            Err(error) => json!({ "error": error }),
        };
        let answer = answer.to_string().into_bytes();
        let length = answer.len() as i32;
        self.store.data_mut().answer = answer;
        length
    }
}

fn memory(caller: &Caller<'_, Host>) -> Result<Memory, Error> {
    (caller.get_export("memory").and_then(Extern::into_memory))
        .ok_or_else(|| Error::new("the script exports no memory"))
}

fn read(caller: &Caller<'_, Host>, at: u32, length: u32) -> Result<Vec<u8>, Error> {
    let data = memory(caller)?.data(caller);
    let range = at as usize..at as usize + length as usize;
    let bytes = data
        .get(range)
        .ok_or_else(|| Error::new("outside the script's memory"))?;
    Ok(bytes.to_vec())
}

fn imports(linker: &mut Linker<Host>) -> Result<(), Error> {
    linker.func_wrap(
        "mrow",
        "log",
        |mut caller: Caller<'_, Host>, at: u32, length: u32| {
            let line = String::from_utf8_lossy(&read(&caller, at, length)?).into_owned();
            info!("Script: {line}");
            caller.data_mut().log.push(line);
            Ok(())
        },
    )?;
    linker.func_wrap(
        "mrow",
        "call",
        |caller: Caller<'_, Host>, at: u32, length: u32| -> Result<i32, Error> {
            Err(Error::host(Ask::Call(read(&caller, at, length)?)))
        },
    )?;
    linker.func_wrap("mrow", "take", |mut caller: Caller<'_, Host>, at: u32| {
        let answer = std::mem::take(&mut caller.data_mut().answer);
        memory(&caller)?
            .write(&mut caller, at as usize, &answer)
            .map_err(|error| Error::new(error.to_string()))
    })?;
    linker.func_wrap(
        "mrow",
        "wait",
        |_: Caller<'_, Host>, seconds: f32| -> Result<(), Error> {
            Err(Error::host(Ask::Wait(seconds.max(0.0))))
        },
    )?;
    Ok(())
}

/// The standard library names functions of an operating system it might
/// need. There is none here: using one stops the script.
fn refuse_others(linker: &mut Linker<Host>, module: &Module) -> Result<(), Error> {
    for import in module.imports().filter(|import| import.module() != "mrow") {
        let ExternType::Func(kind) = import.ty() else {
            continue;
        };
        let name = format!("{}.{}", import.module(), import.name());
        linker.func_new(import.module(), import.name(), kind.clone(), move |_, _, _| {
            Err(Error::new(format!(
                "scripts have no operating system ({name}): no files, clock, random numbers or HashMap"
            )))
        })?;
    }
    Ok(())
}

/// Takes the scripts out while they run, so they can be handed the world.
fn each(world: &mut World, mut go: impl FnMut(&mut World, &mut Script) -> Result<(), Error>) {
    let mut scripts = std::mem::take(&mut world.non_send_mut::<Scripts>().0);
    let mut busy = false;
    for script in scripts.iter_mut().filter(|script| script.error.is_none()) {
        busy |= script.state() != "finished";
        world.resource_mut::<Running>().0 = Some(script.name.clone());
        let before = script.state();
        let told = script.store.data().log.end();
        if let Err(error) = go(world, script) {
            // The script has already logged why it panicked.
            script.fail(match error.as_trap_code() {
                Some(TrapCode::UnreachableCodeReached) => "it stopped itself, see above".into(),
                _ => error.to_string(),
            });
        }
        let log = &script.store.data().log;
        let mut events = world.resource_mut::<Events>();
        for line in log.since(told) {
            events.tell("log", json!({ "script": script.name, "text": line }));
        }
        if before != script.state() {
            events.tell(
                "script",
                json!({ "script": script.name, "state": script.state() }),
            );
        }
    }
    if busy {
        world.resource_mut::<LastRequest>().0 = std::time::Instant::now();
    }
    world.resource_mut::<Running>().0 = None;
    world.non_send_mut::<Scripts>().0 = scripts;
}

fn update(world: &mut World) {
    let dt = world.resource::<Time>().delta_secs();
    each(world, |world, script| {
        script.go_on(world, dt)?;
        match script.update {
            Some(update) => script.tick(world, update, dt),
            None => Ok(()),
        }
    });
}

fn fixed(world: &mut World) {
    let dt = world.resource::<Time>().delta_secs();
    each(world, |world, script| match script.fixed {
        Some(fixed) => script.tick(world, fixed, dt),
        None => Ok(()),
    });
}

fn outside(world: &World) -> Result<(), String> {
    match &world.resource::<Running>().0 {
        Some(_) => Err("scripts cannot load, list or stop scripts".into()),
        None => Ok(()),
    }
}

pub fn load(world: &mut World, params: &Value) -> Answer {
    outside(world)?;
    let path = params
        .get("path")
        .and_then(Value::as_str)
        .ok_or("path is missing")?;
    let path = std::path::Path::new(path);
    let name = (params.get("name").and_then(Value::as_str))
        .or_else(|| path.file_stem()?.to_str())
        .ok_or("name is missing")?;
    let code = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let script = Script::load(name, &code)?;
    stop(world, &json!({ "name": name }))?;
    world.non_send_mut::<Scripts>().0.push(script);
    Ok(json!({ "name": name }))
}

pub fn list(world: &mut World, params: &Value) -> Answer {
    outside(world)?;
    let name = params.get("name").and_then(Value::as_str);
    let after = params.get("after").and_then(Value::as_u64).unwrap_or(0) as usize;
    let scripts = &world.non_send::<Scripts>().0;
    let picked = scripts
        .iter()
        .filter(|script| name.is_none_or(|name| name == script.name));
    Ok(picked
        .map(|script| {
            let log = &script.store.data().log;
            json!({
                "name": script.name, "state": script.state(), "error": script.error,
                "log": log.since(after), "next": log.end(),
            })
        })
        .collect())
}

pub fn stop(world: &mut World, params: &Value) -> Answer {
    outside(world)?;
    let name = params.get("name").and_then(Value::as_str);
    let mut scripts = world.non_send_mut::<Scripts>();
    let before = scripts.0.len();
    scripts
        .0
        .retain(|script| name.is_some_and(|name| name != script.name));
    let stopped = before - scripts.0.len();
    props::clear(world, |owner| {
        owner.is_some_and(|owner| name.is_none_or(|name| name == owner))
    });
    Ok(json!(stopped))
}
