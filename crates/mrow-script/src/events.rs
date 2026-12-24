//! What happens in the game, told to scripts as it does: `mrow.events`
//! returns what came after a number, and `mrow.events+watch` streams it, a
//! batch in every frame that has some.

use std::collections::VecDeque;

use bevy::prelude::*;
use bevy_remote::BrpResult;
use mrow_core::state::AppState;
use mrow_gameplay::{
    car::{CarHit, CarWrecked},
    console::{ConsoleLog, TeleportHold},
    ui_stack::UiStack,
};
use serde_json::{Value, json};

use crate::api::{Answer, short};

/// Events kept for those who ask late.
const KEPT: usize = 2_000;

#[derive(Resource, Default)]
pub struct Events {
    kept: VecDeque<Value>,
    /// The number the next one gets, and the first of this frame.
    next: u64,
    fresh: u64,
}

impl Events {
    /// Adds an event of this kind; `about` is an object with the rest.
    pub fn tell(&mut self, kind: &str, mut about: Value) {
        about["event"] = json!(kind);
        about["n"] = json!(self.next);
        self.next += 1;
        self.kept.push_back(about);
        if self.kept.len() > KEPT {
            self.kept.pop_front();
        }
    }

    fn since(&self, number: u64) -> Vec<Value> {
        let first = self.next - self.kept.len() as u64;
        let skip = number.saturating_sub(first) as usize;
        self.kept.iter().skip(skip).cloned().collect()
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Events>()
        .add_systems(First, |mut events: ResMut<Events>| {
            events.fresh = events.next
        })
        .add_systems(Last, notice);
}

/// `{after?}`: the events numbered `after` and on.
pub fn events(world: &mut World, params: &Value) -> Answer {
    let after = params.get("after").and_then(Value::as_u64).unwrap_or(0);
    let events = world.resource::<Events>();
    Ok(json!({ "events": events.since(after), "next": events.next }))
}

pub fn watch(_: In<Option<Value>>, events: Res<Events>) -> BrpResult<Option<Value>> {
    let fresh = events.since(events.fresh);
    Ok((!fresh.is_empty()).then(|| Value::Array(fresh)))
}

#[derive(Default)]
struct Before {
    state: Option<AppState>,
    teleporting: bool,
    paused: bool,
    running: Option<String>,
}

fn notice(
    mut before: Local<Before>,
    mut events: ResMut<Events>,
    state: Res<State<AppState>>,
    hold: Res<TeleportHold>,
    ui: Res<UiStack>,
    log: Res<ConsoleLog>,
    mut hits: MessageReader<CarHit>,
    mut wrecks: MessageReader<CarWrecked>,
) {
    if before.state != Some(*state.get()) {
        before.state = Some(*state.get());
        events.tell("state", json!({ "app": format!("{:?}", state.get()) }));
    }
    for hit in hits.read() {
        events.tell("hit", json!({ "impact": short(hit.impact) }));
    }
    for _ in wrecks.read() {
        events.tell("wrecked", json!({}));
    }
    if before.teleporting != hold.waiting() {
        before.teleporting = hold.waiting();
        if !hold.waiting() {
            events.tell("arrived", json!({}));
        }
    }
    if before.paused == ui.is_empty() {
        before.paused = !ui.is_empty();
        events.tell("paused", json!({ "on": before.paused }));
    }
    // A search in the background says how it went when it ends.
    if before.running != log.running {
        if let Some(line) = before.running.take()
            && log.running.is_none()
            && let Some((_, outcome)) = log.entries.last()
        {
            events.tell(
                "console",
                json!({ "line": line, "outcome": format!("{outcome:?}") }),
            );
        }
        before.running.clone_from(&log.running);
    }
}
