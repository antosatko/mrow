//! Per-system timing. Bevy's `trace` feature (the game's `profile` feature)
//! wraps every system run in a span named `system`; `system_timing_layer`
//! times those spans, and `Timeline` folds the times into one column per
//! second for the report and heatmap. Without the feature no system spans
//! exist and nothing is recorded.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use bevy::{
    app::App,
    log::{
        BoxedLayer,
        tracing::{
            Subscriber,
            field::{Field, Visit},
            span::{Attributes, Id},
        },
        tracing_subscriber::{Layer, layer::Context, registry::LookupSpan},
    },
};

use crate::state::AppState;

/// Running totals for one system name, written from any thread.
pub(super) struct SystemStat {
    pub name: String,
    pub calls: AtomicU64,
    pub max_ns: AtomicU64,
    /// Time since the timeline last closed a column.
    pending_ns: AtomicU64,
}

/// Every system seen so far, in first-seen order. Global because
/// `LogPlugin::custom_layer` is a plain function that is built before any
/// resource exists.
#[derive(Default)]
struct Registry {
    by_name: HashMap<String, usize>,
    stats: Vec<Arc<SystemStat>>,
}

fn registry() -> &'static Mutex<Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(Mutex::default)
}

fn register(name: String) -> Arc<SystemStat> {
    let mut registry = registry()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if let Some(&index) = registry.by_name.get(&name) {
        return registry.stats[index].clone();
    }
    let stat = Arc::new(SystemStat {
        name: name.clone(),
        calls: AtomicU64::new(0),
        max_ns: AtomicU64::new(0),
        pending_ns: AtomicU64::new(0),
    });
    let index = registry.stats.len();
    registry.stats.push(stat.clone());
    registry.by_name.insert(name, index);
    stat
}

/// Systems whose time is not their own work: ones that run a whole nested
/// schedule (their time includes the systems inside it) and the swapchain
/// wait, which blocks until the display's next refresh under vsync. Reports
/// list them apart so they do not hide the systems worth optimizing.
const NOT_OWN_WORK: [(&str, &str); 5] = [
    (
        "bevy_render::run_render_schedule",
        "runs the render schedule",
    ),
    (
        "bevy_time::fixed::run_fixed_main_schedule",
        "runs FixedMain",
    ),
    ("avian3d::schedule::run_physics_schedule", "runs physics"),
    (
        "avian3d::dynamics::solver::schedule::run_substep_schedule",
        "runs substeps",
    ),
    (
        "bevy_render::view::window::prepare_windows",
        "waits for vsync",
    ),
];

/// Why a system's time is not its own work, if it is one of `NOT_OWN_WORK`.
pub(super) fn not_own_work(name: &str) -> Option<&'static str> {
    NOT_OWN_WORK
        .iter()
        .find(|(system, _)| *system == name)
        .map(|(_, reason)| *reason)
}

/// The systems registered so far, in registry order.
pub(super) fn snapshot() -> Vec<Arc<SystemStat>> {
    registry()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .stats
        .clone()
}

/// For `LogPlugin::custom_layer`: times every `system` span.
pub fn system_timing_layer(_app: &mut App) -> Option<BoxedLayer> {
    Some(Box::new(SystemTimingLayer))
}

struct SystemTimingLayer;

/// Stored on each system span.
struct SpanTiming {
    stat: Arc<SystemStat>,
    entered: Option<Instant>,
}

struct NameVisitor(Option<String>);

impl Visit for NameVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "name" {
            self.0 = Some(value.to_string());
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "name" && self.0.is_none() {
            self.0 = Some(format!("{value:?}"));
        }
    }
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for SystemTimingLayer {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, context: Context<'_, S>) {
        if attributes.metadata().name() != "system" {
            return;
        }
        let mut visitor = NameVisitor(None);
        attributes.record(&mut visitor);
        let (Some(name), Some(span)) = (visitor.0, context.span(id)) else {
            return;
        };
        span.extensions_mut().insert(SpanTiming {
            stat: register(name),
            entered: None,
        });
    }

    fn on_enter(&self, id: &Id, context: Context<'_, S>) {
        let Some(span) = context.span(id) else { return };
        if span.metadata().name() != "system" {
            return;
        }
        if let Some(timing) = span.extensions_mut().get_mut::<SpanTiming>() {
            timing.entered = Some(Instant::now());
        }
    }

    fn on_exit(&self, id: &Id, context: Context<'_, S>) {
        let Some(span) = context.span(id) else { return };
        if span.metadata().name() != "system" {
            return;
        }
        let mut extensions = span.extensions_mut();
        let Some(timing) = extensions.get_mut::<SpanTiming>() else {
            return;
        };
        let Some(entered) = timing.entered.take() else {
            return;
        };
        let nanos = entered.elapsed().as_nanos() as u64;
        let stat = &timing.stat;
        stat.calls.fetch_add(1, Ordering::Relaxed);
        stat.max_ns.fetch_max(nanos, Ordering::Relaxed);
        stat.pending_ns.fetch_add(nanos, Ordering::Relaxed);
    }
}

/// One second of the run.
pub(super) struct Column {
    pub state: AppState,
    pub frames: u32,
}

/// System time per second: `rows[system][column]` in microseconds, rows in
/// registry order.
#[derive(Default)]
pub(super) struct Timeline {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<u32>>,
}

impl Timeline {
    /// Moves every system's time since the last column into a new column.
    pub fn close_column(&mut self, state: AppState, frames: u32) {
        let stats = snapshot();
        let width = self.columns.len();
        self.rows.resize_with(stats.len(), || vec![0; width]);
        for (row, stat) in self.rows.iter_mut().zip(&stats) {
            let nanos = stat.pending_ns.swap(0, Ordering::Relaxed);
            row.push((nanos / 1_000).min(u64::from(u32::MAX)) as u32);
        }
        self.columns.push(Column { state, frames });
    }

    /// Mean milliseconds per frame a row spent in the columns `include`
    /// accepts.
    pub fn ms_per_frame(&self, row: usize, include: impl Fn(&Column) -> bool) -> f64 {
        let (mut micros, mut frames) = (0u64, 0u64);
        for (column, &value) in self.columns.iter().zip(&self.rows[row]) {
            if include(column) {
                micros += u64::from(value);
                frames += u64::from(column.frames);
            }
        }
        if frames == 0 {
            0.0
        } else {
            micros as f64 / frames as f64 / 1000.0
        }
    }
}
