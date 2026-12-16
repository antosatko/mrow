//! The system heatmap: a self-contained HTML page (`heatmap.html` with the
//! run's data filled in) showing each expensive system's time per frame,
//! one column per second, with the `AppState` of each second above it.
//! Schedule runners and the vsync wait are left out (`timing::not_own_work`).

use std::fmt::Write as _;

use super::timing::{self, Timeline};
use crate::state::AppState;

/// How many systems get a row.
const ROWS: usize = 60;

const TEMPLATE: &str = include_str!("heatmap.html");

pub(super) fn html(timeline: &Timeline) -> String {
    TEMPLATE.replace("/*DATA*/", &data(timeline))
}

/// The run as a JSON object literal for the page's script.
fn data(timeline: &Timeline) -> String {
    let stats = timing::snapshot();
    let rows = timeline.rows.len().min(stats.len());
    let mut order: Vec<(usize, f64)> = (0..rows)
        .filter(|&row| timing::not_own_work(&stats[row].name).is_none())
        .map(|row| (row, timeline.ms_per_frame(row, |_| true)))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    order.truncate(ROWS);

    let mut state_names: Vec<AppState> = Vec::new();
    for column in &timeline.columns {
        if !state_names.contains(&column.state) {
            state_names.push(column.state);
        }
    }

    let mut out = String::from("{\"names\":[");
    for (i, &(row, _)) in order.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_string(&mut out, &stats[row].name);
    }
    out.push_str("],\"stateNames\":[");
    for (i, state) in state_names.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_string(&mut out, &format!("{state:?}"));
    }
    out.push_str("],\"states\":[");
    for (i, column) in timeline.columns.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_string(&mut out, &format!("{:?}", column.state));
    }
    out.push_str("],\"frames\":[");
    for (i, column) in timeline.columns.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}", column.frames);
    }
    out.push_str("],\"values\":[");
    for (i, &(row, _)) in order.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('[');
        for (c, (column, &micros)) in timeline.columns.iter().zip(&timeline.rows[row]).enumerate() {
            if c > 0 {
                out.push(',');
            }
            let ms = f64::from(micros) / f64::from(column.frames.max(1)) / 1000.0;
            let _ = write!(out, "{}", (ms * 1000.0).round() / 1000.0);
        }
        out.push(']');
    }
    out.push_str("]}");
    out
}

/// A JSON string that is also safe inside a `<script>` element.
fn push_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            ch if ch.is_control() => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}
