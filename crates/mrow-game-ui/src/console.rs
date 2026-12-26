//! The developer console window's state and projection: the line being
//! typed and those sent before, the log ViewModel worded from gameplay's
//! `ConsoleLog`, and filling and focusing the command field when the window
//! opens, a line is sent, or an earlier one is recalled.

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    text::{EditableText, TextEdit},
};
use mrow_ui::{CarbonInline, CarbonStrings, show_node};

use crate::{
    forecast::weather_name,
    garage::model_label,
    gun_building::{upgrade_name, utility_name},
};
use mrow_gameplay::{
    console::{CommandName, ConsoleLog, ConsoleOutcome, ParseError, TeleportTarget},
    parts::{Finish, PartSlot, Pattern},
    ui_stack::{UiLayer, UiStack},
    utilities::Utility,
    vehicle::VehicleModel,
    weapons::Upgrade,
};

/// Longest command line, in characters.
pub(crate) const MAX_COMMAND_CHARS: usize = 60;
/// Lines the Up key can bring back.
const HISTORY: usize = 50;

/// The command being typed, the ones typed before, and what the field
/// should be filled with and focused on the next projection.
#[derive(Resource, Debug, Default)]
pub(crate) struct ConsoleInput {
    pub(crate) text: String,
    /// Replaces the field's text, with the cursor at its end.
    fill: Option<String>,
    /// Lines sent, oldest first, and how far back Up has gone.
    history: Vec<String>,
    back: usize,
}

impl ConsoleInput {
    /// Takes the typed line, remembers it, and empties the field.
    pub(crate) fn send(&mut self) -> String {
        let line = std::mem::take(&mut self.text);
        if !line.trim().is_empty() && self.history.last() != Some(&line) {
            self.history.push(line.clone());
            let excess = self.history.len().saturating_sub(HISTORY);
            self.history.drain(..excess);
        }
        self.back = 0;
        self.fill = Some(String::new());
        line
    }
}

/// The console's command field (the Carbon `text_field` frame).
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ConsoleField;

/// The text that shows the console log.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ConsoleLogText;

/// The button that stops what runs in the background, shown only then.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ConsoleStopButton;

/// The console log as shown: each line run and its outcome, and whether a
/// line still runs in the background.
#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct ConsoleViewModel {
    text: String,
    running: bool,
}

pub(crate) fn sync_console_view_model(
    log: Res<ConsoleLog>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<ConsoleViewModel>,
) {
    if !log.is_changed() && !strings.is_changed() {
        return;
    }
    let mut lines = Vec::new();
    for (line, outcome) in &log.entries {
        lines.push(strings.plain("console.command", &[("line", text(line))]));
        lines.push(outcome_text(&strings, outcome));
    }
    if lines.is_empty() {
        lines.push(strings.plain("console.welcome", &[]));
    }
    view_model.set_if_neq(ConsoleViewModel {
        text: lines.join("\n"),
        running: log.running.is_some(),
    });
}

fn text(value: &str) -> CarbonInline {
    CarbonInline::text(value.to_owned())
}

fn targets() -> String {
    TeleportTarget::ALL.map(TeleportTarget::id).join(", ")
}

fn names(upgrades: &[Upgrade]) -> String {
    let keys: Vec<_> = upgrades.iter().map(|upgrade| upgrade.key()).collect();
    keys.join(", ")
}

/// What a command takes and does.
fn usage(strings: &CarbonStrings, name: CommandName) -> String {
    strings.plain(
        &format!("console.commands.{}", name.id()),
        &[
            ("targets", text(&targets())),
            (
                "cars",
                text(&VehicleModel::ALL.map(VehicleModel::key).join(", ")),
            ),
            ("slots", text(&PartSlot::ALL.map(PartSlot::key).join(", "))),
            ("finishes", text(&Finish::ALL.map(Finish::key).join(", "))),
            ("patterns", text(&Pattern::ALL.map(Pattern::key).join(", "))),
        ],
    )
}

fn outcome_text(strings: &CarbonStrings, outcome: &ConsoleOutcome) -> String {
    let plain = |key: &str, args: &[(&str, CarbonInline)]| strings.plain(key, args);
    let switched = |on: bool, name: &str| {
        let state = if on { "on" } else { "off" };
        strings.plain(&format!("console.{name}_{state}"), &[])
    };
    match outcome {
        ConsoleOutcome::Help(None) => CommandName::ALL.map(|name| usage(strings, name)).join("\n"),
        ConsoleOutcome::Help(Some(name)) => usage(strings, *name),
        ConsoleOutcome::Error(error) => match error {
            ParseError::UnknownCommand(word) => {
                plain("console.unknown_command", &[("command", text(word))])
            }
            ParseError::UnknownTarget(word) => plain(
                "console.unknown_target",
                &[("target", text(word)), ("targets", text(&targets()))],
            ),
            ParseError::UnknownUpgrade(word, matches) if matches.is_empty() => plain(
                "console.unknown_upgrade",
                &[
                    ("upgrade", text(word)),
                    ("upgrades", text(&names(&Upgrade::ALL))),
                ],
            ),
            ParseError::UnknownUpgrade(word, matches) => plain(
                "console.several_upgrades",
                &[("upgrade", text(word)), ("upgrades", text(&names(matches)))],
            ),
            ParseError::UnknownPart(word, slot) => {
                let parts: Vec<_> = slot.parts().iter().map(|part| part.key).collect();
                plain(
                    "console.unknown_part",
                    &[("part", text(word)), ("parts", text(&parts.join(", ")))],
                )
            }
            ParseError::UnknownUtility(word) => plain(
                "console.unknown_utility",
                &[
                    ("utility", text(word)),
                    (
                        "utilities",
                        text(&Utility::ALL.map(Utility::key).join(", ")),
                    ),
                ],
            ),
            ParseError::Usage(name) => usage(strings, *name),
        },
        ConsoleOutcome::NoCar => plain("console.no_car", &[]),
        ConsoleOutcome::Teleported { target, distance } => plain(
            "console.teleported",
            &[
                ("target", text(target.id())),
                ("distance", text(&format!("{:.1}", distance / 1000.0))),
            ],
        ),
        ConsoleOutcome::TeleportedTo { at, distance } => plain(
            "console.teleported_to",
            &[
                ("x", text(&format!("{:.0}", at.x))),
                ("z", text(&format!("{:.0}", at.y))),
                ("distance", text(&format!("{:.1}", distance / 1000.0))),
            ],
        ),
        ConsoleOutcome::NotFound(target) => {
            plain("console.not_found", &[("target", text(target.id()))])
        }
        ConsoleOutcome::Searching(target) => {
            plain("console.searching", &[("target", text(target.id()))])
        }
        ConsoleOutcome::Stopped(Some(line)) => plain("console.stopped", &[("line", text(line))]),
        ConsoleOutcome::Stopped(None) => plain("console.nothing_running", &[]),
        ConsoleOutcome::Position { at, seed, biome } => plain(
            "console.position",
            &[
                ("x", text(&format!("{:.0}", at.x))),
                ("z", text(&format!("{:.0}", at.z))),
                ("height", text(&format!("{:.0}", at.y))),
                ("biome", text(TeleportTarget::Biome(*biome).id())),
                ("seed", text(&seed.to_string())),
            ],
        ),
        ConsoleOutcome::MapStarted { span } => plain(
            "console.map_started",
            &[("span", text(&format!("{:.1}", span / 1000.0)))],
        ),
        ConsoleOutcome::MapBusy => plain("console.map_busy", &[]),
        ConsoleOutcome::MapSaved(folder) => plain(
            "console.map_saved",
            &[("folder", text(&folder.display().to_string()))],
        ),
        ConsoleOutcome::MapFailed(error) => plain("console.map_failed", &[("error", text(error))]),
        ConsoleOutcome::Seed(seed) => plain("console.seed", &[("seed", text(&seed.to_string()))]),
        ConsoleOutcome::NewWorld(seed) => {
            plain("console.new_world", &[("seed", text(&seed.to_string()))])
        }
        ConsoleOutcome::Speed(speed) => {
            plain("console.speed", &[("speed", text(&format!("{speed:.0}")))])
        }
        ConsoleOutcome::Time(scale) => {
            plain("console.time", &[("scale", text(&scale.to_string()))])
        }
        ConsoleOutcome::Repaired => plain("console.repaired", &[]),
        ConsoleOutcome::Swapped(model) => {
            let car = strings.plain(model_label(*model), &[]);
            plain("console.swapped", &[("car", text(&car))])
        }
        ConsoleOutcome::Refitted => plain("console.refitted", &[]),
        ConsoleOutcome::Freecam(on) => switched(*on, "freecam"),
        ConsoleOutcome::Tuned(values) => {
            let values: Vec<_> = (values.iter())
                .map(|(name, value)| format!("{name} {value}"))
                .collect();
            plain("console.tuned", &[("values", text(&values.join(", ")))])
        }
        ConsoleOutcome::God(on) => switched(*on, "god"),
        ConsoleOutcome::Enemies(on) => switched(*on, "enemies"),
        ConsoleOutcome::Given { upgrade, count } => {
            let count = ("count", text(&count.to_string()));
            match upgrade {
                Some(upgrade) => plain(
                    "console.given",
                    &[count, ("upgrade", text(&upgrade_name(strings, *upgrade)))],
                ),
                None => plain("console.given_all", &[count]),
            }
        }
        ConsoleOutcome::Utility(Some(utility)) => plain(
            "console.utility",
            &[("utility", text(&utility_name(strings, *utility)))],
        ),
        ConsoleOutcome::Utility(None) => plain("console.utility_all", &[]),
        ConsoleOutcome::Scrap(scrap) => {
            plain("console.scrap", &[("scrap", text(&scrap.to_string()))])
        }
        ConsoleOutcome::Spawning(count) => {
            plain("console.spawning", &[("count", text(&count.to_string()))])
        }
        ConsoleOutcome::Killed(count) => {
            plain("console.killed", &[("count", text(&count.to_string()))])
        }
        ConsoleOutcome::Weather(Some(kind)) => plain(
            "console.weather",
            &[("weather", text(&weather_name(strings, *kind)))],
        ),
        ConsoleOutcome::Hour(Some(hour)) => {
            plain("console.hour", &[("hour", text(&hour.to_string()))])
        }
        ConsoleOutcome::Hour(None) => plain("console.hour_auto", &[]),
        ConsoleOutcome::Heard => plain("console.heard", &[]),
        ConsoleOutcome::Effect => plain("console.effect", &[]),
        ConsoleOutcome::Fireflies { distance, turn, .. } => plain(
            "console.fireflies",
            &[
                ("distance", text(&format!("{distance:.0}"))),
                ("turn", text(&format!("{:.0}", turn.abs()))),
                (
                    "side",
                    text(&plain(
                        if *turn < 0.0 {
                            "console.fireflies_left"
                        } else {
                            "console.fireflies_right"
                        },
                        &[],
                    )),
                ),
            ],
        ),
        ConsoleOutcome::Ghost => plain("console.ghost", &[]),
        ConsoleOutcome::NoGathering => plain("console.no_gathering", &[]),
        ConsoleOutcome::NoSwamp => plain("console.no_swamp", &[]),
        ConsoleOutcome::Raft(out) => switched(*out, "raft"),
        ConsoleOutcome::Siege => plain("console.siege", &[]),
        ConsoleOutcome::NoTown => plain("console.no_town", &[]),
        ConsoleOutcome::NoRaft => plain("console.no_raft", &[]),
        ConsoleOutcome::Weather(None) => plain("console.weather_auto", &[]),
        ConsoleOutcome::NoEnemies => plain("console.no_enemies", &[]),
        ConsoleOutcome::NotInRace => plain("console.not_in_race", &[]),
    }
}

pub(crate) fn console_projection(
    view_model: Res<ConsoleViewModel>,
    added: Query<(), Or<(Added<ConsoleLogText>, Added<ConsoleStopButton>)>>,
    mut texts: Query<&mut Text, With<ConsoleLogText>>,
    mut stops: Query<&mut Node, With<ConsoleStopButton>>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for mut text in &mut texts {
        if text.0 != view_model.text {
            text.0.clone_from(&view_model.text);
        }
    }
    for mut node in &mut stops {
        show_node(&mut node, view_model.running);
    }
}

/// Keeps the newest line in view: scrolls the log to its end whenever its
/// length or the pane changes.
pub(crate) fn scroll_console_to_end(
    logs: Query<&ChildOf, With<ConsoleLogText>>,
    mut panes: Query<(&ComputedNode, &mut ScrollPosition)>,
    mut last: Local<Vec2>,
) {
    for parent in &logs {
        let Ok((node, mut scroll)) = panes.get_mut(parent.parent()) else {
            continue;
        };
        let extent = Vec2::new(node.content_size.y, node.size.y);
        if *last == extent {
            continue;
        }
        *last = extent;
        scroll.y = (extent.x - extent.y).max(0.0) * node.inverse_scale_factor;
    }
}

/// Asks for an empty, focused field whenever the console opens.
pub(crate) fn reset_console_on_open(ui: Res<UiStack>, mut input: ResMut<ConsoleInput>) {
    if ui.is_changed() && ui.contains(UiLayer::Console) {
        input.back = 0;
        input.text.clear();
        input.fill = Some(String::new());
    }
}

/// Up and Down bring back lines sent before. Like Enter, these are the text
/// field's own keys, not rebindable actions; the field consumes them, so
/// they are read here rather than by an observer on its frame.
pub(crate) fn recall_console_line(
    mut keys: MessageReader<KeyboardInput>,
    ui: Res<UiStack>,
    mut input: ResMut<ConsoleInput>,
) {
    let step: isize = keys
        .read()
        .filter(|key| key.state == ButtonState::Pressed)
        .map(|key| match key.key_code {
            KeyCode::ArrowUp => 1,
            KeyCode::ArrowDown => -1,
            _ => 0,
        })
        .sum();
    if step == 0 || !ui.contains(UiLayer::Console) {
        return;
    }
    let back = input
        .back
        .saturating_add_signed(step)
        .min(input.history.len());
    if back == input.back {
        return;
    }
    input.back = back;
    // All the way forward again is an empty field.
    let line = input.history.iter().rev().nth(back.wrapping_sub(1));
    let line = line.cloned().unwrap_or_default();
    input.text.clone_from(&line);
    input.fill = Some(line);
}

/// Fills the command field and gives it keyboard focus when asked.
pub(crate) fn focus_console_field(
    mut input: ResMut<ConsoleInput>,
    ui: Res<UiStack>,
    fields: Query<&Children, With<ConsoleField>>,
    mut texts: Query<&mut EditableText>,
    mut focus: ResMut<InputFocus>,
) {
    if input.fill.is_none() || !ui.contains(UiLayer::Console) {
        return;
    }
    let line = input.fill.take().unwrap_or_default();
    for children in &fields {
        for child in children.iter() {
            if let Ok(mut text) = texts.get_mut(child) {
                text.clear();
                if !line.is_empty() {
                    text.queue_edit(TextEdit::Insert(line.as_str().into()));
                }
                focus.set(child, FocusCause::Navigated);
            }
        }
    }
}
