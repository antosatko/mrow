//! What a script holds on to between frames: the car's controls, the car in
//! its place, the camera, and the frame times measured.

use avian3d::prelude::*;
use bevy::{
    diagnostic::DiagnosticsStore,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
use mrow_core::state::AppState;
use mrow_gameplay::{
    camera::{GameplayCamera, follow_car},
    car::{Car, CarControls, CarHit, CarTelemetry, CarTuning, heading, steer_limit, upright},
    console::TeleportHold,
    screenshots::pass_times,
};
use serde_json::{Value, json};

use crate::api::{Answer, in_game, need, number, numbers, short, vector};

/// Passes of the graphics card listed there, the longest first.
const PASSES: usize = 16;
/// Frame times kept for `mrow.frames`.
const FRAMES: usize = 20_000;

#[derive(Resource, Default)]
struct Pilot {
    controls: Option<Held>,
    hold: bool,
    /// Where the car is held, once it is.
    place: Option<Transform>,
    camera: Option<Aim>,
    frames: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Held {
    throttle: f32,
    brake: f32,
    steer: f32,
    handbrake: bool,
    /// Seconds left; `None` until told otherwise.
    left: Option<f32>,
}

#[derive(Clone, Copy)]
enum Aim {
    /// Metres forward of the car and up, degrees turned left and up.
    Offset([f32; 4]),
    Fixed(Transform),
}

pub fn plugin(app: &mut App) {
    let playing = in_state(AppState::InGame);
    app.init_resource::<Pilot>()
        .add_systems(First, measure)
        .add_systems(FixedFirst, steer.run_if(playing.clone()))
        .add_systems(FixedLast, keep.run_if(playing.clone()))
        .add_systems(
            PostUpdate,
            aim.after(follow_car)
                .before(TransformSystems::Propagate)
                .run_if(playing),
        )
        // The next drive starts with nothing held.
        .add_systems(OnEnter(AppState::Loading), |mut pilot: ResMut<Pilot>| {
            *pilot = Pilot::default();
        });
}

pub fn drive(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let any = ["throttle", "brake", "steer", "handbrake"];
    let controls = any
        .iter()
        .any(|key| params.get(key).is_some())
        .then(|| Held {
            throttle: number(params, "throttle").unwrap_or(0.0).clamp(-1.0, 1.0),
            brake: number(params, "brake").unwrap_or(0.0).clamp(0.0, 1.0),
            steer: number(params, "steer").unwrap_or(0.0).clamp(-1.0, 1.0),
            handbrake: params
                .get("handbrake")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            left: number(params, "seconds"),
        });
    world.resource_mut::<Pilot>().controls = controls;
    if controls.is_none() {
        *world.resource_mut::<CarControls>() = CarControls::default();
    }
    Ok(json!(controls.is_some()))
}

/// Overrides what the keyboard asks, right before the physics step.
fn steer(
    time: Res<Time>,
    telemetry: Res<CarTelemetry>,
    tuning: Res<CarTuning>,
    mut pilot: ResMut<Pilot>,
    mut controls: ResMut<CarControls>,
) {
    let Some(held) = &mut pilot.controls else {
        return;
    };
    controls.set_if_neq(CarControls {
        throttle: held.throttle,
        brake: held.brake,
        handbrake: held.handbrake,
        steer_input: held.steer,
        steer_angle: held.steer * steer_limit(telemetry.rolling) * tuning.steering,
    });
    if let Some(left) = &mut held.left {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            pilot.controls = None;
            controls.set_if_neq(CarControls::default());
        }
    }
}

pub fn hold(world: &mut World, params: &Value) -> Answer {
    let on = params
        .get("on")
        .and_then(Value::as_bool)
        .ok_or("on must be true or false")?;
    let mut pilot = world.resource_mut::<Pilot>();
    pilot.hold = on;
    pilot.place = None;
    Ok(json!(on))
}

type Body = (
    &'static mut Transform,
    &'static mut LinearVelocity,
    &'static mut AngularVelocity,
);

fn keep(teleport: Res<TeleportHold>, mut pilot: ResMut<Pilot>, mut cars: Query<Body, With<Car>>) {
    if !pilot.hold {
        return;
    }
    if teleport.waiting() {
        pilot.place = None;
        return;
    }
    for (mut car, mut speed, mut spin) in &mut cars {
        *car = *pilot.place.get_or_insert(*car);
        speed.0 = Vec3::ZERO;
        spin.0 = Vec3::ZERO;
    }
}

pub fn push(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let by = need(params, "by")?;
    let turn = vector(params, "spin")?.unwrap_or_default();
    let mut cars = world.query_filtered::<Body, With<Car>>();
    for (_, mut speed, mut spin) in cars.iter_mut(world) {
        speed.0 += by;
        spin.0 += turn;
    }
    Ok(Value::Null)
}

pub fn hit(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let is = |name: &str| params.get(name).and_then(Value::as_bool) == Some(true);
    let impact = number(params, "impact").ok_or("impact must be a number")?;
    let mut hit = if is("enemy") {
        CarHit::enemy(impact)
    } else {
        CarHit::world(impact)
    };
    if is("blast") {
        hit = hit.blast();
    }
    if let Some(from) = number(params, "from") {
        let mut cars = world.query_filtered::<&Transform, With<Car>>();
        let car = cars.iter(world).next().ok_or("there is no car")?;
        let turn = Quat::from_rotation_y(-from.to_radians());
        hit = hit.toward(car.rotation * turn * Vec3::NEG_Z);
    }
    world.write_message(hit);
    Ok(Value::Null)
}

pub fn place(world: &mut World, params: &Value) -> Answer {
    in_game(world)?;
    let at = need(params, "at")?;
    let yaw = number(params, "heading").map(f32::to_radians);
    let mut cars = world.query_filtered::<&Transform, With<Car>>();
    let car = cars.iter(world).next().ok_or("there is no car")?;
    let yaw = yaw.unwrap_or_else(|| heading(car.rotation));
    let place = Transform::from_translation(at).with_rotation(upright(yaw));
    // Held there until the land around has loaded.
    world.resource_mut::<TeleportHold>().hold_at(place);
    world.resource_mut::<Pilot>().place = None;
    Ok(Value::Null)
}

pub fn camera(world: &mut World, params: &Value) -> Answer {
    let aim = if let Some(offset) = params.get("offset") {
        let offset = numbers::<4>(offset).ok_or("offset must be [forward, up, yaw, pitch]")?;
        Some(Aim::Offset(offset))
    } else if params.get("at").is_some() {
        let (at, look) = (need(params, "at")?, need(params, "look")?);
        if at.distance(look) < 0.01 {
            return Err("at and look are the same point".into());
        }
        Some(Aim::Fixed(
            Transform::from_translation(at).looking_at(look, Vec3::Y),
        ))
    } else {
        None
    };
    world.resource_mut::<Pilot>().camera = aim;
    Ok(json!(aim.is_some()))
}

fn aim(
    pilot: Res<Pilot>,
    cars: Query<&Transform, (With<Car>, Without<GameplayCamera>)>,
    mut cameras: Query<&mut Transform, With<GameplayCamera>>,
) {
    let (Some(aim), Ok(car), Ok(mut camera)) = (pilot.camera, cars.single(), cameras.single_mut())
    else {
        return;
    };
    *camera = match aim {
        Aim::Fixed(place) => place,
        Aim::Offset([forward, up, yaw, pitch]) => {
            let level = Quat::from_rotation_y(heading(car.rotation));
            Transform {
                translation: car.translation + level * Vec3::new(0.0, up, -forward),
                rotation: level
                    * Quat::from_rotation_y(yaw.to_radians())
                    * Quat::from_rotation_x(pitch.to_radians()),
                scale: camera.scale,
            }
        }
    };
}

pub fn shot(world: &mut World, params: &Value) -> Answer {
    let path = params
        .get("path")
        .and_then(Value::as_str)
        .ok_or("path is missing")?;
    let path = std::path::PathBuf::from(path);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    world
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
    Ok(Value::Null)
}

fn measure(time: Res<Time<Real>>, mut pilot: ResMut<Pilot>) {
    if pilot.frames.len() < FRAMES {
        pilot.frames.push(time.delta_secs() * 1000.0);
    }
}

pub fn frames(world: &mut World, params: &Value) -> Answer {
    let mut pilot = world.resource_mut::<Pilot>();
    let mut times = pilot.frames.clone();
    if params.get("reset").and_then(Value::as_bool) == Some(true) {
        pilot.frames.clear();
    }
    if times.is_empty() {
        return Ok(json!({ "count": 0 }));
    }
    times.sort_by(f32::total_cmp);
    let passes: Vec<Value> = (world.get_resource::<DiagnosticsStore>())
        .map(pass_times)
        .unwrap_or_default()
        .into_iter()
        .take(PASSES)
        .map(|(name, time)| json!([name, short(time as f32)]))
        .collect();
    let share = |part: f32| short(times[((times.len() - 1) as f32 * part) as usize]);
    Ok(json!({
        "count": times.len(),
        "mean": short(times.iter().sum::<f32>() / times.len() as f32),
        "median": share(0.5), "p99": share(0.99), "worst": share(1.0),
        "gpu": passes,
    }))
}
