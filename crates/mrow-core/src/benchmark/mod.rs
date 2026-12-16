//! Performance recording: frame times and entity counts per `AppState`, the
//! process's CPU and memory use, and (with the `profile` feature) the time
//! each system takes. Written to `benchmark.txt` and `benchmark-heatmap.html`
//! in the data folder when the game closes; the previous run's files stay as
//! `.bak` for comparison.

mod heatmap;
mod report;
mod sampler;
mod timing;

use std::{
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use bevy::{
    ecs::entity::Entities,
    platform::cell::SyncCell,
    prelude::*,
    render::renderer::RenderAdapterInfo,
    window::PrimaryWindow,
    winit::{UpdateMode, WinitSettings},
};

pub use timing::system_timing_layer;

use crate::{
    state::AppState,
    storage::{DataFile, Storage},
};
use sampler::{MachineInfo, SamplerMessage};
use timing::Timeline;

/// Frame-time histogram resolution and range; slower frames share the last
/// bucket.
const BUCKET_MS: f32 = 0.1;
const BUCKETS: usize = 2_000;
/// A frame slower than this (below 30 FPS) counts as a hitch.
const HITCH_MS: f32 = 1000.0 / 30.0;
/// The length of one timeline column.
const COLUMN: Duration = Duration::from_secs(1);

pub struct BenchmarkPlugin;

impl Plugin for BenchmarkPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Benchmark::start())
            .add_systems(Last, (record_frame, write_on_exit).chain());
    }
}

#[derive(Default)]
struct Totals {
    sum: f64,
    peak: f64,
    count: u64,
}

impl Totals {
    fn add(&mut self, value: f64) {
        self.sum += value;
        self.peak = self.peak.max(value);
        self.count += 1;
    }

    fn mean(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.sum / self.count as f64
        }
    }
}

/// What one `AppState` cost while it was active.
struct StateStats {
    state: AppState,
    seconds: f64,
    histogram: Vec<u32>,
    frame_ms: Totals,
    hitches: u64,
    entities: Totals,
    cpu_percent: Totals,
    memory_bytes: Totals,
    /// The app updated only on input in this state (`WinitSettings`), so
    /// frame times include idle waits.
    reactive: bool,
}

impl StateStats {
    fn new(state: AppState) -> Self {
        Self {
            state,
            seconds: 0.0,
            histogram: vec![0; BUCKETS],
            frame_ms: Totals::default(),
            hitches: 0,
            entities: Totals::default(),
            cpu_percent: Totals::default(),
            memory_bytes: Totals::default(),
            reactive: false,
        }
    }

    /// The frame time (ms) that `fraction` of frames were at or under.
    fn percentile(&self, fraction: f64) -> f32 {
        let target = ((self.frame_ms.count as f64 * fraction).ceil() as u64).max(1);
        let mut seen = 0;
        for (bucket, &frames) in self.histogram.iter().enumerate() {
            seen += u64::from(frames);
            if seen >= target {
                return (bucket + 1) as f32 * BUCKET_MS;
            }
        }
        BUCKETS as f32 * BUCKET_MS
    }
}

#[derive(Resource)]
struct Benchmark {
    started: Instant,
    states: Vec<StateStats>,
    samples: SyncCell<Receiver<SamplerMessage>>,
    machine: Option<MachineInfo>,
    /// Kept so the report can still be written if the app is dropped
    /// without an `AppExit` message reaching `write_on_exit`.
    storage: Option<Storage>,
    gpu: Option<String>,
    window: Option<String>,
    timeline: Timeline,
    /// The open timeline column: when it started, its state, its frames.
    column_started: Instant,
    column_state: AppState,
    column_frames: u32,
    /// Counting live entities walks every slot, so it runs once a second.
    last_entity_count: Option<Instant>,
    written: bool,
}

impl Benchmark {
    fn start() -> Self {
        Self {
            started: Instant::now(),
            states: Vec::new(),
            samples: SyncCell::new(sampler::spawn()),
            machine: None,
            storage: None,
            gpu: None,
            window: None,
            timeline: Timeline::default(),
            column_started: Instant::now(),
            column_state: AppState::default(),
            column_frames: 0,
            last_entity_count: None,
            written: false,
        }
    }

    fn stats(&mut self, state: AppState) -> &mut StateStats {
        let index = match self.states.iter().position(|stats| stats.state == state) {
            Some(index) => index,
            None => {
                self.states.push(StateStats::new(state));
                self.states.len() - 1
            }
        };
        &mut self.states[index]
    }

    /// Adds a frame to the open column, closing it first when a second has
    /// passed or the state changed, so each column has one state.
    fn add_to_timeline(&mut self, state: AppState) {
        if self.column_frames > 0
            && (self.column_state != state || self.column_started.elapsed() >= COLUMN)
        {
            self.close_column();
        }
        if self.column_frames == 0 {
            self.column_started = Instant::now();
            self.column_state = state;
        }
        self.column_frames += 1;
    }

    fn close_column(&mut self) {
        if self.column_frames > 0 {
            self.timeline
                .close_column(self.column_state, self.column_frames);
            self.column_frames = 0;
        }
    }

    fn write(&mut self) {
        if self.written {
            return;
        }
        self.written = true;
        self.close_column();
        let Some(storage) = self.storage.clone() else {
            return;
        };
        let files = [
            (DataFile::Benchmark, report::text(self)),
            (DataFile::BenchmarkHeatmap, heatmap::html(&self.timeline)),
        ];
        for (file, contents) in files {
            match storage.write(file, &contents) {
                Ok(()) => info!("Benchmark written to {}", storage.path(file).display()),
                Err(error) => error!("Could not write the benchmark: {error}"),
            }
        }
    }
}

impl Drop for Benchmark {
    fn drop(&mut self) {
        self.write();
    }
}

fn record_frame(
    mut benchmark: ResMut<Benchmark>,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    storage: Res<Storage>,
    gpu: Option<Res<RenderAdapterInfo>>,
    window: Query<&Window, With<PrimaryWindow>>,
    entities: &Entities,
    winit: Option<Res<WinitSettings>>,
) {
    let benchmark = &mut *benchmark;
    if benchmark.storage.is_none() {
        benchmark.storage = Some(storage.clone());
    }
    if benchmark.gpu.is_none()
        && let Some(gpu) = gpu
    {
        benchmark.gpu = Some(format!(
            "{} ({:?}, {})",
            gpu.name, gpu.backend, gpu.driver_info
        ));
    }
    // The last size and present mode seen; vsync (Fifo) caps the frame rate.
    if let Ok(window) = window.single() {
        benchmark.window = Some(format!(
            "{}x{}, {:?}",
            window.physical_width(),
            window.physical_height(),
            window.present_mode
        ));
    }

    let state = *state.get();
    let mut samples = Vec::new();
    while let Ok(message) = benchmark.samples.get().try_recv() {
        match message {
            SamplerMessage::Machine(machine) => benchmark.machine = Some(machine),
            SamplerMessage::Sample(sample) => samples.push(sample),
        }
    }

    let delta = time.delta();
    // The first frame includes startup.
    if delta.is_zero() || time.first_update() == time.last_update() {
        return;
    }
    benchmark.add_to_timeline(state);
    let frame_ms = delta.as_secs_f32() * 1000.0;
    let entity_count = if benchmark
        .last_entity_count
        .is_none_or(|last| last.elapsed() >= COLUMN)
    {
        benchmark.last_entity_count = Some(Instant::now());
        Some(entities.count_spawned())
    } else {
        None
    };
    let stats = benchmark.stats(state);
    if winit.is_some_and(|winit| winit.focused_mode != UpdateMode::Continuous) {
        stats.reactive = true;
    }
    stats.seconds += delta.as_secs_f64();
    let bucket = ((frame_ms / BUCKET_MS) as usize).min(BUCKETS - 1);
    stats.histogram[bucket] += 1;
    stats.frame_ms.add(f64::from(frame_ms));
    if frame_ms > HITCH_MS {
        stats.hitches += 1;
    }
    if let Some(count) = entity_count {
        stats.entities.add(f64::from(count));
    }
    for sample in samples {
        stats.cpu_percent.add(f64::from(sample.cpu_percent));
        stats.memory_bytes.add(sample.memory_bytes as f64);
    }
}

fn write_on_exit(mut exits: MessageReader<AppExit>, mut benchmark: ResMut<Benchmark>) {
    if exits.read().next().is_some() {
        benchmark.write();
    }
}
