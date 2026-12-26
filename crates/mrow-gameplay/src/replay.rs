//! Records each drive and plays one back, a developer tool for crashes: what
//! the driver does, and five times a second where everything is, so playback
//! stays on course. How to use it is in `docs/design/performance.md`.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use avian3d::prelude::{AngularVelocity, LinearVelocity};
use bevy::{
    input::InputSystems, platform::collections::HashMap, prelude::*, window::PrimaryWindow,
};
use mrow_core::{
    state::AppState,
    storage::{DataFile, Storage},
};

use crate::{
    GameStartMode, SaveSlot,
    camera::{GameplayCamera, follow_car},
    car::{Car, CarControls},
    console::TeleportHold,
    controls::{ActionInput, Binding, InputAction, Keybinds},
    persistence::GameSnapshot,
    preferences,
    settings::PlayerSettings,
};

/// Variable saying how many times to play the recording.
const TIMES_VARIABLE: &str = "MROW_REPLAY_TIMES";
const TRACK: &str = "track.txt";
const SAVE: &str = "saves/quicksave.txt";
const SETTINGS: &str = "settings.txt";
/// Fixed steps between two snapshots: 200 ms at 64 steps a second.
const SNAPSHOT_STEPS: u32 = 13;
/// Recordings kept; older ones are deleted.
const KEPT: usize = 10;
/// A car this many metres from the last snapshot was teleported.
const JUMP: f32 = 30.0;
/// The actions played back. Those that open windows are left out: a window
/// pauses the drive, and nothing would close it.
const PLAYED: [InputAction; 8] = [
    InputAction::Handbrake,
    InputAction::ResetCar,
    InputAction::CameraView,
    InputAction::Aim,
    InputAction::FireMain,
    InputAction::UseFront,
    InputAction::UseBack,
    InputAction::UseSide,
];

/// Records every drive, or plays the recording `MROW_REPLAY` names.
pub struct ReplayPlugin;

impl Plugin for ReplayPlugin {
    fn build(&self, app: &mut App) {
        let Some(folder) = Storage::replayed() else {
            app.add_systems(
                FixedLast,
                (begin, record).chain().run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), finish)
            .add_systems(Last, finish.run_if(on_message::<AppExit>));
            return;
        };
        let replay = match open(&folder, app.world().resource::<Storage>()) {
            Ok(replay) => replay,
            Err(error) => {
                error!("Could not replay {}: {error}", folder.display());
                return;
            }
        };
        // It must not take the keyboard from whoever works meanwhile.
        let mut windows = app.world_mut().query::<&mut Window>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.focused = false;
            (window.resolution).set_physical_resolution(replay.window.x, replay.window.y);
        }
        app.insert_resource(replay)
            .add_systems(PreUpdate, press.after(InputSystems))
            .add_systems(Update, start)
            .add_systems(FixedFirst, drive.run_if(in_state(AppState::InGame)))
            .add_systems(FixedLast, correct.run_if(in_state(AppState::InGame)))
            .add_systems(
                PostUpdate,
                aim.after(follow_car).before(TransformSystems::Propagate),
            )
            .add_systems(Last, report.run_if(in_state(AppState::InGame)));
    }
}

/// What the driver does from `step` on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Driving {
    controls: CarControls,
    /// One bit for each of `PLAYED` held.
    held: u32,
}

/// Where the car and the camera are at a step.
#[derive(Clone, Copy, Debug)]
struct Snapshot {
    car: Transform,
    speed: Vec3,
    spin: Vec3,
    camera: Transform,
    fov: f32,
}

/// The recording being written. Every line goes to the file at once, so
/// that a crash loses nothing.
#[derive(Resource)]
struct Recorder {
    file: File,
    step: u32,
    last: Option<Driving>,
}

impl Recorder {
    fn create(folder: &Path, save: &str, settings: &str, window: UVec2) -> io::Result<Self> {
        fs::create_dir_all(folder.join("saves"))?;
        fs::write(folder.join(SAVE), save)?;
        fs::write(folder.join(SETTINGS), settings)?;
        let mut file = File::create(folder.join(TRACK))?;
        writeln!(file, "window {} {}", window.x, window.y)?;
        Ok(Self {
            file,
            step: 0,
            last: None,
        })
    }
}

fn begin(
    recorder: Option<Res<Recorder>>,
    // Whether this drive could not be recorded.
    mut failed: Local<bool>,
    game: GameSnapshot,
    storage: Res<Storage>,
    settings: Res<PlayerSettings>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    if recorder.is_some() || *failed {
        return;
    }
    let replays = storage.replays_folder();
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let folder = replays.join(seconds.to_string());
    let made = game.text(None).and_then(|save| {
        let settings = preferences::to_text(&settings);
        Recorder::create(&folder, &save, &settings, window.physical_size())
    });
    match made {
        Ok(recorder) => {
            info!("Recording this drive to {}", folder.display());
            commands.insert_resource(recorder);
            forget_old(&replays);
        }
        Err(error) => {
            warn!("Could not record this drive: {error}");
            *failed = true;
        }
    }
}

/// Deletes all but the newest `KEPT` recordings.
fn forget_old(replays: &Path) {
    let Ok(entries) = fs::read_dir(replays) else {
        return;
    };
    let mut old: Vec<(u64, PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(TRACK).exists())
        .filter_map(|path| Some((path.file_name()?.to_str()?.parse().ok()?, path)))
        .collect();
    old.sort();
    for (_, path) in old.iter().rev().skip(KEPT) {
        if let Err(error) = fs::remove_dir_all(path) {
            warn!("Could not delete {}: {error}", path.display());
        }
    }
}

fn record(
    recorder: Option<ResMut<Recorder>>,
    controls: Res<CarControls>,
    input: ActionInput,
    cars: Query<(&Transform, &LinearVelocity, &AngularVelocity), With<Car>>,
    cameras: Query<(&Transform, &Projection), With<GameplayCamera>>,
    mut commands: Commands,
) {
    let Some(mut recorder) = recorder else {
        return;
    };
    let step = recorder.step;
    recorder.step += 1;
    let mut lines = String::new();
    let held = (PLAYED.iter().enumerate())
        .filter(|(_, action)| input.pressed(**action))
        .fold(0, |held, (i, _)| held | 1 << i);
    let driving = Driving {
        controls: *controls,
        held,
    };
    if recorder.last != Some(driving) {
        recorder.last = Some(driving);
        lines += &driving.line(step);
    }
    if step.is_multiple_of(SNAPSHOT_STEPS)
        && let (Ok((car, speed, spin)), Ok((camera, projection))) =
            (cars.single(), cameras.single())
    {
        let fov = match projection {
            Projection::Perspective(perspective) => perspective.fov,
            _ => 1.0,
        };
        let snapshot = Snapshot {
            car: *car,
            speed: speed.0,
            spin: spin.0,
            camera: *camera,
            fov,
        };
        lines += &snapshot.line(step);
    }
    if let Err(error) = recorder.file.write_all(lines.as_bytes()) {
        warn!("Stopped recording this drive: {error}");
        commands.remove_resource::<Recorder>();
    }
}

/// Marks the recording as one that did not crash.
fn finish(recorder: Option<ResMut<Recorder>>, mut commands: Commands) {
    if let Some(mut recorder) = recorder {
        if let Err(error) = writeln!(recorder.file, "end") {
            warn!("Could not finish the recording: {error}");
        }
        commands.remove_resource::<Recorder>();
    }
}

impl Driving {
    fn line(&self, step: u32) -> String {
        let c = self.controls;
        format!(
            "drive {step} {} {} {} {} {} {}\n",
            c.throttle,
            c.brake,
            u8::from(c.handbrake),
            c.steer_input,
            c.steer_angle,
            self.held
        )
    }

    fn parse(numbers: &[f32]) -> Option<Self> {
        let &[throttle, brake, handbrake, steer_input, steer_angle, held] = numbers else {
            return None;
        };
        Some(Self {
            controls: CarControls {
                throttle,
                brake,
                handbrake: handbrake != 0.0,
                steer_input,
                steer_angle,
            },
            held: held as u32,
        })
    }
}

impl Snapshot {
    fn line(&self, step: u32) -> String {
        let place = |at: &Transform| [at.translation.extend(0.0), Vec4::from(at.rotation)];
        let [car, turn] = place(&self.car);
        let [camera, look] = place(&self.camera);
        let mut line = format!("at {step}");
        let numbers = (car.xyz().to_array().into_iter())
            .chain(turn.to_array())
            .chain(self.speed.to_array())
            .chain(self.spin.to_array())
            .chain(camera.xyz().to_array())
            .chain(look.to_array())
            .chain([self.fov]);
        for number in numbers {
            line += &format!(" {number}");
        }
        line + "\n"
    }

    fn parse(numbers: &[f32]) -> Option<Self> {
        if numbers.len() != 21 {
            return None;
        }
        let place = |n: &[f32]| {
            Transform::from_translation(Vec3::from_slice(n))
                .with_rotation(Quat::from_slice(&n[3..]).normalize())
        };
        Some(Self {
            car: place(&numbers[..7]),
            speed: Vec3::from_slice(&numbers[7..]),
            spin: Vec3::from_slice(&numbers[10..]),
            camera: place(&numbers[13..20]),
            fov: numbers[20],
        })
    }
}

/// The recording being played.
#[derive(Resource)]
struct Replay {
    driving: Vec<(u32, Driving)>,
    snapshots: Vec<(u32, Snapshot)>,
    window: UVec2,
    step: u32,
    /// Times it is still to be played, this one included.
    times: u32,
}

impl Replay {
    fn now(&self) -> Driving {
        let next = self.driving.partition_point(|(step, _)| *step <= self.step);
        next.checked_sub(1)
            .map_or_else(default, |i| self.driving[i].1)
    }

    /// The snapshots before and after now, and how far it is between them.
    fn around(&self) -> Option<(&Snapshot, &Snapshot, f32)> {
        let next = (self.snapshots).partition_point(|(step, _)| *step <= self.step);
        let (from, before) = self.snapshots.get(next.checked_sub(1)?)?;
        let (to, after) = self
            .snapshots
            .get(next)
            .unwrap_or(&self.snapshots[next - 1]);
        let share = (self.step - from) as f32 / (to - from).max(1) as f32;
        Some((before, after, share))
    }
}

/// Reads the recording in `folder` and lays its save and settings out where
/// this run keeps its own. The run is windowed and silent.
fn open(folder: &Path, storage: &Storage) -> io::Result<Replay> {
    let track = fs::read_to_string(folder.join(TRACK))?;
    let run = storage.path(DataFile::Settings);
    let run = run.parent().unwrap_or(folder);
    fs::create_dir_all(run.join("saves"))?;
    fs::copy(folder.join(SAVE), run.join(SAVE))?;
    let settings: String = (fs::read_to_string(folder.join(SETTINGS))?.lines())
        .map(|line| match line.split_once('=') {
            Some(("fullscreen", _)) => "fullscreen=false\n".to_owned(),
            Some(("volume", _)) => "volume=0\n".to_owned(),
            _ => format!("{line}\n"),
        })
        .collect();
    fs::write(run.join(SETTINGS), settings)?;

    let mut replay = Replay {
        driving: Vec::new(),
        snapshots: Vec::new(),
        window: UVec2::new(1600, 900),
        step: 0,
        times: (std::env::var(TIMES_VARIABLE).ok())
            .and_then(|times| times.parse().ok())
            .unwrap_or(1),
    };
    for line in track.lines() {
        let mut words = line.split(' ');
        let kind = words.next();
        // A crash can cut the last line short; it is left out.
        let Ok(numbers) = words.map(str::parse).collect::<Result<Vec<f32>, _>>() else {
            continue;
        };
        let Some((&first, rest)) = numbers.split_first() else {
            continue;
        };
        let step = first as u32;
        match kind {
            Some("window") if rest.len() == 1 => replay.window = UVec2::new(step, rest[0] as u32),
            Some("drive") => replay
                .driving
                .extend(Driving::parse(rest).map(|d| (step, d))),
            Some("at") => replay
                .snapshots
                .extend(Snapshot::parse(rest).map(|s| (step, s))),
            _ => {}
        }
    }
    if replay.snapshots.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "it is empty"));
    }
    Ok(replay)
}

/// Continues the recorded save from the main menu.
fn start(
    state: Res<State<AppState>>,
    mut started: Local<bool>,
    mut mode: ResMut<GameStartMode>,
    mut next: ResMut<NextState<AppState>>,
) {
    if !*started && *state.get() == AppState::MainMenu {
        *started = true;
        *mode = GameStartMode::Load(SaveSlot::Autosave);
        next.set(AppState::Loading);
    }
}

/// Holds down what was held, for all that reads `ActionInput`.
fn press(
    replay: Res<Replay>,
    keybinds: Res<Keybinds>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
) {
    let held = replay.now().held;
    for (i, action) in PLAYED.into_iter().enumerate() {
        let hold = held & 1 << i != 0;
        match keybinds.bindings(action).into_iter().flatten().next() {
            Some(Binding::Key(key)) if hold => keys.press(key),
            Some(Binding::Key(key)) => keys.release(key),
            Some(Binding::Mouse(button)) if hold => mouse.press(button),
            Some(Binding::Mouse(button)) => mouse.release(button),
            None => {}
        }
    }
}

fn drive(replay: Res<Replay>, mut controls: ResMut<CarControls>) {
    controls.set_if_neq(replay.now().controls);
}

/// Puts the car back on course at each snapshot, and moves on.
fn correct(
    mut replay: ResMut<Replay>,
    mut hold: ResMut<TeleportHold>,
    mut cars: Query<(&mut Transform, &mut LinearVelocity, &mut AngularVelocity), With<Car>>,
    mut exit: MessageWriter<AppExit>,
) {
    let step = replay.step;
    let found = (replay.snapshots).binary_search_by_key(&step, |(step, _)| *step);
    if let Ok(i) = found
        && let Ok((mut car, mut speed, mut spin)) = cars.single_mut()
    {
        let snapshot = replay.snapshots[i].1;
        // Compared with the recording rather than the car, which may still
        // be held from the jump before.
        let last = i.checked_sub(1).map_or(*car, |i| replay.snapshots[i].1.car);
        if last.translation.distance(snapshot.car.translation) > JUMP {
            hold.hold_at(snapshot.car);
        } else if !hold.waiting() {
            *car = snapshot.car;
            speed.0 = snapshot.speed;
            spin.0 = snapshot.spin;
        }
    }
    replay.step += 1;
    if replay.snapshots.last().is_some_and(|(end, _)| *end < step) {
        replay.times = replay.times.saturating_sub(1);
        info!("Replay: at its end, {} more to go", replay.times);
        if replay.times == 0 {
            exit.write(AppExit::Success);
        }
        replay.step = 0;
    }
}

fn aim(
    replay: Res<Replay>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<GameplayCamera>>,
) {
    let Some((before, after, share)) = replay.around() else {
        return;
    };
    let (from, to) = (before.camera, after.camera);
    let jumped = from.translation.distance(to.translation) > JUMP;
    let share = if jumped { 0.0 } else { share };
    for (mut camera, mut projection) in &mut cameras {
        camera.translation = from.translation.lerp(to.translation, share);
        camera.rotation = from.rotation.slerp(to.rotation, share);
        if let Projection::Perspective(perspective) = projection.as_mut() {
            perspective.fov = before.fov.lerp(after.fov, share);
        }
    }
}

/// Logs each frame and what appeared in it.
fn report(
    replay: Res<Replay>,
    time: Res<Time<Real>>,
    cameras: Query<&Transform, With<GameplayCamera>>,
    added: Query<Option<&Name>, Added<Mesh3d>>,
    mut frame: Local<u32>,
) {
    *frame += 1;
    let mut counts = HashMap::<&str, u32>::default();
    for name in &added {
        *counts
            .entry(name.map_or("unnamed", Name::as_str))
            .or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_unstable();
    let camera = cameras
        .iter()
        .next()
        .map_or(Vec3::ZERO, |at| at.translation);
    info!(
        "Replay: frame {} step {} took {:.0} ms, camera {camera:.1}, new {counts:?}",
        *frame,
        replay.step,
        time.delta_secs() * 1000.0,
    );
}
