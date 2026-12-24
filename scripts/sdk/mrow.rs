//! What WebAssembly scripts are written with: `mrow::script!`, talking to
//! the game (`call` and its shorthands), waiting, logging and checking.
//! `tools/mrow.py run` compiles it and links it to a script by itself.
//! The manual is `docs/scripting/wasm.md`.

mod json;

use std::sync::atomic::{AtomicU32, Ordering};

pub use json::{Json, quoted};

/// Three numbers, as positions, directions and sizes: x east, y up, z south.
pub type Vec3 = [f32; 3];

mod host {
    #[link(wasm_import_module = "mrow")]
    unsafe extern "C" {
        pub fn log(at: *const u8, length: usize);
        pub fn call(at: *const u8, length: usize) -> usize;
        pub fn take(at: *mut u8);
        pub fn wait(seconds: f32);
    }
}

/// Exports the functions named, which must be in scope: `run()` goes from
/// top to bottom and may wait; `update(dt: f32)` runs every frame and
/// `fixed(dt: f32)` every physics step.
#[macro_export]
macro_rules! script {
    ($($name:ident),+ $(,)?) => {
        #[unsafe(no_mangle)]
        extern "C" fn mrow_abi() -> i32 {
            $crate::report_panics();
            1
        }
        $($crate::script!(@ $name);)+
    };
    (@ run) => {
        #[unsafe(no_mangle)]
        extern "C" fn mrow_run() {
            run();
            $crate::sum_up();
        }
    };
    (@ update) => {
        #[unsafe(no_mangle)]
        extern "C" fn mrow_update(dt: f32) { update(dt) }
    };
    (@ fixed) => {
        #[unsafe(no_mangle)]
        extern "C" fn mrow_fixed(dt: f32) { fixed(dt) }
    };
}

/// Writes a line to the script's log, like `println!`.
#[macro_export]
macro_rules! log {
    ($($words:tt)*) => { $crate::log_line(&format!($($words)*)) };
}

/// Logs whether something holds, and counts it: `check!(kmh > 50.0, "went
/// {kmh} km/h")`. A script with a failed check fails as a whole at the end.
#[macro_export]
macro_rules! check {
    ($holds:expr, $($words:tt)+) => { $crate::checked($holds, &format!($($words)+)) };
    ($holds:expr) => { $crate::checked($holds, stringify!($holds)) };
}

static PASSED: AtomicU32 = AtomicU32::new(0);
static FAILED: AtomicU32 = AtomicU32::new(0);

pub fn log_line(line: &str) {
    unsafe { host::log(line.as_ptr(), line.len()) }
}

pub fn checked(holds: bool, what: &str) -> bool {
    let (count, word) = if holds {
        (&PASSED, "ok  ")
    } else {
        (&FAILED, "FAIL")
    };
    count.fetch_add(1, Ordering::Relaxed);
    log_line(&format!("{word} {what}"));
    holds
}

#[doc(hidden)]
pub fn report_panics() {
    std::panic::set_hook(Box::new(|panic| log_line(&format!("{panic}"))));
}

#[doc(hidden)]
pub fn sum_up() {
    let (passed, failed) = (
        PASSED.load(Ordering::Relaxed),
        FAILED.load(Ordering::Relaxed),
    );
    if failed > 0 {
        log_line(&format!("{failed} of {} checks failed", passed + failed));
        std::process::abort();
    }
}

/// Lets the game go on for this long, in seconds of game time; `wait(0.0)`
/// for a frame. Only in `run`.
pub fn wait(seconds: f32) {
    unsafe { host::wait(seconds) }
}

/// Calls any method of the game with parameters as JSON text, such as
/// `call("mrow.ground", r#"{"x": 1, "z": 2}"#)`.
pub fn call(method: &str, params: &str) -> Result<Json, String> {
    let question = format!("{{\"method\":{},\"params\":{params}}}", quoted(method));
    let mut answer = vec![0; unsafe { host::call(question.as_ptr(), question.len()) }];
    unsafe { host::take(answer.as_mut_ptr()) };
    let text = String::from_utf8(answer).map_err(|error| error.to_string())?;
    let answer = Json::parse(&text)?;
    match answer.get("error") {
        Some(error) => Err(error.text().to_owned()),
        None => Ok(answer["ok"].clone()),
    }
}

/// `call`, stopping the script if the game refuses.
#[track_caller]
pub fn ask(method: &str, params: &str) -> Json {
    match call(method, params) {
        Ok(answer) => answer,
        Err(error) => panic!("{method} {params}: {error}"),
    }
}

/// Runs a console line, such as `"speed 90"`; whether it worked, and what
/// it said.
#[track_caller]
pub fn command(line: &str) -> (bool, String) {
    let answer = ask("mrow.do", &format!("{{\"line\":{}}}", quoted(line)));
    (answer["ok"].truth(), answer["outcome"].text().to_owned())
}

/// Teleports to a console target such as `"road"`, or `"120 -340"`, and
/// waits for the land there.
#[track_caller]
pub fn teleport(target: &str) {
    let (ok, said) = command(&format!("&tp {target}"));
    assert!(ok, "tp {target}: {said}");
    wait_ready();
}

/// Waits until the car stands on loaded land.
pub fn wait_ready() {
    // The first frame starts the search or the hold.
    wait(0.0);
    while !state()["ready"].truth() {
        wait(0.1);
    }
}

pub fn state() -> Json {
    ask("mrow.state", "{}")
}

#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub pos: Vec3,
    pub velocity: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    pub kmh: f32,
    /// Degrees.
    pub heading: f32,
    /// Metres from the ground to the car's middle.
    pub above_ground: f32,
    pub wheels_down: u32,
    /// From 0 to 1.
    pub durability: f32,
}

pub fn car() -> Car {
    let state = state();
    let car = &state["car"];
    Car {
        pos: car["pos"].vec3(),
        velocity: car["velocity"].vec3(),
        forward: car["forward"].vec3(),
        up: car["up"].vec3(),
        kmh: car["kmh"].number(),
        heading: car["heading"].number(),
        above_ground: car["above_ground"].number(),
        wheels_down: car["wheels_down"].number() as u32,
        durability: car["durability"].number(),
    }
}

/// Holds the pedals and the wheel until told otherwise. Throttle and steer
/// go from -1 to 1; positive steers left.
pub fn drive(throttle: f32, steer: f32) {
    ask(
        "mrow.drive",
        &format!("{{\"throttle\":{throttle},\"steer\":{steer}}}"),
    );
}

pub fn brake(brake: f32) {
    ask("mrow.drive", &format!("{{\"brake\":{brake}}}"));
}

/// Gives the controls back.
pub fn let_go() {
    ask("mrow.drive", "{}");
}

/// Adds to the car's velocity, in m/s.
pub fn push(by: Vec3) {
    ask("mrow.push", &format!("{{\"by\":{by:?}}}"));
}

/// The ground's height, in metres.
pub fn height(x: f32, z: f32) -> f32 {
    ask("mrow.ground", &format!("{{\"x\":{x},\"z\":{z}}}"))["height"].number()
}

/// Puts a box in the world; `body` is `"static"`, `"dynamic"` or `"none"`.
/// It goes when the script stops.
pub fn spawn_box(at: Vec3, size: Vec3, body: &str) -> u64 {
    let params = format!(
        "{{\"shape\":\"box\",\"at\":{at:?},\"size\":{size:?},\"body\":{}}}",
        quoted(body)
    );
    ask("mrow.spawn", &params)["id"].whole()
}

pub fn despawn(id: u64) {
    ask("mrow.despawn", &format!("{{\"id\":{id}}}"));
}

/// The first thing between two points, leaving out the car, as `mrow.ray`
/// answers.
pub fn ray(from: Vec3, to: Vec3) -> Option<Json> {
    let params = format!("{{\"from\":{from:?},\"to\":{to:?},\"car\":false}}");
    Some(ask("mrow.ray", &params)).filter(|hit| *hit != Json::Null)
}

/// Saves a picture of the window at an absolute path.
pub fn shot(path: &str) {
    ask("mrow.shot", &format!("{{\"path\":{}}}", quoted(path)));
    wait(0.5);
}

/// `a + b * times`, for points along a direction.
pub fn along(a: Vec3, b: Vec3, times: f32) -> Vec3 {
    [
        a[0] + b[0] * times,
        a[1] + b[1] * times,
        a[2] + b[2] * times,
    ]
}

pub fn distance(a: Vec3, b: Vec3) -> f32 {
    let [x, y, z] = along(a, b, -1.0);
    (x * x + y * y + z * z).sqrt()
}
