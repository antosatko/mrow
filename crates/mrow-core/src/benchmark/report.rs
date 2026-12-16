//! The plain-text benchmark report: machine, per-state frame statistics,
//! and the most expensive systems.

use std::{fmt::Write as _, sync::atomic::Ordering};

use super::{Benchmark, HITCH_MS, timing};
use crate::state::AppState;

/// How many systems the table lists.
const TOP_SYSTEMS: usize = 50;

pub(super) fn text(benchmark: &Benchmark) -> String {
    let mut out = String::new();
    header(&mut out, benchmark);
    states(&mut out, benchmark);
    systems(&mut out, benchmark);
    out
}

fn megabytes(bytes: f64) -> String {
    format!("{:.0} MB", bytes / (1024.0 * 1024.0))
}

fn header(out: &mut String, benchmark: &Benchmark) {
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let unknown = "unknown".to_string();
    let _ = writeln!(out, "Mrow benchmark");
    let _ = writeln!(out, "Build:    {build}");
    let _ = writeln!(
        out,
        "Duration: {:.1} s",
        benchmark.started.elapsed().as_secs_f64()
    );
    if let Some(machine) = &benchmark.machine {
        let _ = writeln!(
            out,
            "CPU:      {} ({} logical cores)",
            machine.cpu, machine.logical_cores
        );
        let _ = writeln!(out, "RAM:      {}", megabytes(machine.memory_bytes as f64));
    }
    let _ = writeln!(
        out,
        "GPU:      {}",
        benchmark.gpu.as_ref().unwrap_or(&unknown)
    );
    let _ = writeln!(
        out,
        "Window:   {}",
        benchmark.window.as_ref().unwrap_or(&unknown)
    );
}

fn states(out: &mut String, benchmark: &Benchmark) {
    let cores = benchmark
        .machine
        .as_ref()
        .map_or(1, |machine| machine.logical_cores.max(1)) as f64;
    for stats in &benchmark.states {
        let frames = stats.frame_ms.count;
        if frames == 0 {
            continue;
        }
        let mean_ms = stats.frame_ms.mean();
        let p99 = stats.percentile(0.99);
        let _ = writeln!(out, "\n== {:?} ==", stats.state);
        let _ = writeln!(out, "Time:       {:.1} s, {frames} frames", stats.seconds);
        if stats.reactive {
            let _ = writeln!(
                out,
                "Updates:    on input only; FPS, frame times and hitches include idle waits"
            );
        }
        let _ = writeln!(
            out,
            "FPS:        {:.1} average, {:.1} at 1% low",
            1000.0 / mean_ms,
            1000.0 / f64::from(p99)
        );
        let _ = writeln!(
            out,
            "Frame (ms): mean {:.2}, p50 {:.1}, p95 {:.1}, p99 {:.1}, max {:.1}",
            mean_ms,
            stats.percentile(0.50),
            stats.percentile(0.95),
            p99,
            stats.frame_ms.peak
        );
        let _ = writeln!(
            out,
            "Hitches:    {} frames over {:.1} ms ({:.2}%)",
            stats.hitches,
            HITCH_MS,
            stats.hitches as f64 * 100.0 / frames as f64
        );
        let _ = writeln!(
            out,
            "Entities:   {:.0} average, {:.0} peak",
            stats.entities.mean(),
            stats.entities.peak
        );
        if stats.cpu_percent.count > 0 {
            let _ = writeln!(
                out,
                "CPU:        {:.0}% of one core average ({:.1}% of all cores), {:.0}% peak",
                stats.cpu_percent.mean(),
                stats.cpu_percent.mean() / cores,
                stats.cpu_percent.peak
            );
            let _ = writeln!(
                out,
                "Memory:     {} average, {} peak",
                megabytes(stats.memory_bytes.mean()),
                megabytes(stats.memory_bytes.peak)
            );
        }
    }
}

fn systems(out: &mut String, benchmark: &Benchmark) {
    let timeline = &benchmark.timeline;
    let stats = timing::snapshot();
    let _ = writeln!(out, "\n== Systems ==");
    if stats.is_empty() || timeline.columns.is_empty() {
        let _ = writeln!(
            out,
            "Not recorded. Build with `--features profile` to time every system."
        );
        return;
    }
    let _ = writeln!(
        out,
        "Milliseconds per frame each system ran (main and render worlds; systems on\n\
         different threads overlap, so the sum can exceed the frame time).\n\
         Top {TOP_SYSTEMS} by the whole run; see benchmark-heatmap.html for time.\n"
    );

    // States in the order they first appeared.
    let mut seen: Vec<AppState> = Vec::new();
    for column in &timeline.columns {
        if !seen.contains(&column.state) {
            seen.push(column.state);
        }
    }
    let total_frames: u64 = timeline
        .columns
        .iter()
        .map(|column| u64::from(column.frames))
        .sum();

    let rows = timeline.rows.len().min(stats.len());
    let mut order: Vec<(usize, f64)> = (0..rows)
        .map(|row| (row, timeline.ms_per_frame(row, |_| true)))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));

    let (own, other): (Vec<_>, Vec<_>) = order
        .into_iter()
        .partition(|&(row, _)| timing::not_own_work(&stats[row].name).is_none());
    let table = Table {
        timeline,
        stats: &stats,
        states: &seen,
        total_frames,
    };
    table.write(out, own.iter().take(TOP_SYSTEMS), |_| None);
    let _ = writeln!(
        out,
        "\nNot their own work: schedule runners include the systems above, and\n\
         the vsync wait is idle time until the display's next refresh.\n"
    );
    table.write(out, other.iter(), timing::not_own_work);
}

struct Table<'a> {
    timeline: &'a timing::Timeline,
    stats: &'a [std::sync::Arc<timing::SystemStat>],
    states: &'a [AppState],
    total_frames: u64,
}

impl Table<'_> {
    fn write<'r>(
        &self,
        out: &mut String,
        rows: impl Iterator<Item = &'r (usize, f64)>,
        note: impl Fn(&str) -> Option<&'static str>,
    ) {
        let mut heading = format!("{:>8}", "all");
        for state in self.states {
            let name = format!("{state:?}");
            let _ = write!(heading, " {:>9}", &name[..name.len().min(9)]);
        }
        let _ = writeln!(out, "{heading} {:>9} {:>7}  system", "max call", "calls/f");
        for &(row, all) in rows {
            let stat = &self.stats[row];
            let mut line = format!("{all:>8.3}");
            for &state in self.states {
                let ms = self
                    .timeline
                    .ms_per_frame(row, |column| column.state == state);
                let _ = write!(line, " {ms:>9.3}");
            }
            let max_ms = stat.max_ns.load(Ordering::Relaxed) as f64 / 1e6;
            let calls = stat.calls.load(Ordering::Relaxed) as f64 / self.total_frames.max(1) as f64;
            let note = note(&stat.name).map_or(String::new(), |note| format!(" ({note})"));
            let _ = writeln!(
                out,
                "{line} {max_ms:>9.2} {calls:>7.1}  {}{note}",
                stat.name
            );
        }
    }
}
