//! Physics rule: try a force or a rule of play every physics step.
use std::sync::Mutex;

use mrow::*;

mrow::script!(run, fixed);

/// What lasts from step to step goes in a static.
static HIGHEST: Mutex<f32> = Mutex::new(0.0);

fn run() {
    wait_ready();
    command("speed 60");
    wait(5.0);
    log!("highest: {:.1} m above the ground", HIGHEST.lock().unwrap());
}

fn fixed(dt: f32) {
    let car = car();
    // Half of gravity taken back, as on a small planet.
    if car.above_ground < 20.0 {
        push([0.0, 9.81 * 0.5 * dt, 0.0]);
    }
    let mut highest = HIGHEST.lock().unwrap();
    *highest = highest.max(car.above_ground);
}
