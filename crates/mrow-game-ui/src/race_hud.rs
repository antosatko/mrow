//! What the HUD says of a race (the next gate and the way to it, the clock,
//! the place, the countdown) and the window with its result: their ViewModel
//! and projection.

use bevy::prelude::*;
use mrow_ui::{CarbonInline, CarbonStrings, CarbonTheme, show_node};

use crate::{
    races::{medal_name, race_time},
    strings::number,
};
use mrow_gameplay::{
    camera::GameplayCamera,
    car::Car,
    race::{CUT, Loss, Race, RaceEntry, RaceKind, RaceNote, RaceOutcome, RacePhase},
    settings::PlayerSettings,
};

/// Seconds the call to go stays.
const GO_TIME: f32 = 1.2;
/// The same for how many cars are left.
const CALL_TIME: f32 = 1.8;
/// Seconds left on the clock at which it turns red.
const HURRY: f32 = 6.0;
/// Angles from the view's middle, in radians, up to which a gate is ahead,
/// and beyond which it is behind.
const AHEAD: f32 = 0.45;
const BEHIND: f32 = 2.2;

/// A part of the race HUD the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RacePart {
    /// The next gate among all, or the lap round a loop.
    #[default]
    Gate,
    /// Time left, in a timed run or until the last car is out.
    Left,
    Clock,
    Place,
    /// How far the next gate is and where.
    Bearing,
    /// The countdown.
    Call,
}

/// A line of the result window.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ResultText {
    #[default]
    Headline,
    Time,
    Medal,
    Best,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct RaceHudViewModel {
    gate: String,
    left: String,
    hurry: bool,
    clock: String,
    place: String,
    bearing: String,
    call: String,
    result: [String; 4],
}

pub(crate) fn sync_race_hud_view_model(
    race: Res<Race>,
    entry: Res<RaceEntry>,
    strings: Res<CarbonStrings>,
    settings: Res<PlayerSettings>,
    cars: Query<&Transform, With<Car>>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    parts: Query<(), With<RacePart>>,
    mut view_model: ResMut<RaceHudViewModel>,
) {
    // Only races have the HUD for one.
    if parts.is_empty() {
        return;
    }
    let speed = |speed: f32| {
        let unit = settings.speed_unit;
        let name = strings.text(&format!("hud.{}", unit.key()));
        CarbonInline::text(format!("{:.0} {name}", unit.convert(speed)))
    };
    let count = race.gates().len();
    let gate = if race.cut.is_some() {
        strings.plain("race.hud.running", &[("count", number(race.running))])
    } else if let Some((lap, laps)) = race.lap() {
        strings.plain(
            "race.hud.lap",
            &[("lap", number(lap)), ("laps", number(laps))],
        )
    } else if race.course().hidden {
        String::new()
    } else if race.next + 1 >= count {
        strings.text("race.hud.finish")
    } else {
        strings.plain(
            "race.hud.checkpoint",
            &[
                ("number", number(race.next + 1)),
                ("count", number(count - 1)),
            ],
        )
    };
    let metres = |metres: f32| number((metres / 10.0).round() * 10.0);
    let note = race.note.map(|note| match note {
        RaceNote::TrainBehind(gap) => {
            strings.plain("race.hud.train_behind", &[("distance", metres(gap))])
        }
        RaceNote::HeldUp(gap) => strings.plain("race.hud.held_up", &[("distance", metres(gap))]),
        RaceNote::Derailed => strings.text("race.hud.derailed"),
        RaceNote::OffTrack(left) => {
            let left = CarbonInline::text(format!("{left:.1}"));
            strings.plain("race.hud.off_track", &[("seconds", left)])
        }
        RaceNote::OnRoof(seconds) => {
            let time = CarbonInline::text(race_time(seconds));
            strings.plain("race.hud.on_roof", &[("time", time)])
        }
        RaceNote::OffRoof => strings.text("race.hud.off_roof"),
        RaceNote::GhostAhead(gap) => {
            strings.plain("race.hud.ghost_ahead", &[("distance", metres(gap))])
        }
        RaceNote::GhostBehind(gap) => {
            strings.plain("race.hud.ghost_behind", &[("distance", metres(gap))])
        }
        RaceNote::UnderFire => strings.text("race.hud.under_fire"),
        RaceNote::InTheLight => strings.text("race.hud.in_light"),
        RaceNote::InTheDark(gap) => {
            let gap = number(gap.ceil());
            strings.plain("race.hud.in_dark", &[("distance", gap)])
        }
        RaceNote::HeadStart(left) => {
            let left = number(left.ceil());
            strings.plain("race.hud.head_start", &[("seconds", left)])
        }
        RaceNote::PackBehind(gap) => strings.plain("race.hud.pack", &[("distance", metres(gap))]),
        RaceNote::StayAbove(least) => {
            strings.plain("race.hud.stay_above", &[("speed", speed(least))])
        }
        RaceNote::SpeedUp { least, left } => {
            let left = CarbonInline::text(format!("{left:.1}"));
            strings.plain(
                "race.hud.speed_up",
                &[("speed", speed(least)), ("seconds", left)],
            )
        }
        RaceNote::Ruined { share, hits } => {
            let share = number((share * 100.0).floor());
            if hits > 1 {
                let hits = number(hits as usize);
                strings.plain("race.hud.ruined_row", &[("percent", share), ("hits", hits)])
            } else {
                strings.plain("race.hud.ruined", &[("percent", share)])
            }
        }
        RaceNote::TankBehind(gap) => {
            strings.plain("race.hud.tank_behind", &[("distance", metres(gap))])
        }
        RaceNote::TankAhead(gap) => {
            strings.plain("race.hud.tank_ahead", &[("distance", metres(gap))])
        }
        RaceNote::PackLost => strings.text("race.hud.pack_lost"),
        RaceNote::Landings(left) => {
            strings.plain("race.hud.landings", &[("count", number(left as usize))])
        }
        RaceNote::Stalled(left) => {
            let left = CarbonInline::text(format!("{left:.1}"));
            strings.plain("race.hud.stalled", &[("seconds", left)])
        }
        RaceNote::BoxedIn(left) => {
            let left = CarbonInline::text(format!("{left:.1}"));
            strings.plain("race.hud.boxed_in", &[("seconds", left)])
        }
    });
    let bearing = match (race.next_gate(), cars.single(), cameras.single()) {
        _ if let Some(note) = note => note,
        _ if race.cut.is_some() => {
            if race.place == race.running {
                strings.text("race.hud.last")
            } else {
                strings.plain(
                    "race.hud.last_behind",
                    &[("distance", metres(race.last_behind))],
                )
            }
        }
        (Some(gate), Ok(car), Ok(camera)) if !race.course().hidden => {
            let way = gate.at.xz() - car.translation.xz();
            let view = camera.forward().xz();
            // X is east and Z south, so a positive angle is to the right.
            let angle = view.angle_to(way);
            let side = if angle.abs() < AHEAD {
                "race.hud.ahead"
            } else if angle.abs() > BEHIND {
                "race.hud.behind"
            } else if angle > 0.0 {
                "race.hud.right"
            } else {
                "race.hud.left"
            };
            strings.plain(side, &[("distance", metres(way.length()))])
        }
        _ => String::new(),
    };
    let call = match race.phase {
        // The last half second before the count shows nothing.
        RacePhase::Grid(left) if left <= 3.0 => format!("{:.0}", left.ceil()),
        RacePhase::Running if race.clock < GO_TIME => strings.text("race.hud.go"),
        RacePhase::Running
            if race.clock > CUT && race.cut.is_some_and(|cut| cut > CUT - CALL_TIME) =>
        {
            strings.plain("race.hud.left_running", &[("count", number(race.running))])
        }
        _ => String::new(),
    };
    let place = if race.ranked {
        strings.plain(
            "race.hud.place",
            &[
                ("place", number(race.place)),
                ("field", number(race.running)),
            ],
        )
    } else {
        String::new()
    };
    let result = match &race.phase {
        RacePhase::Over(outcome) => result(&strings, outcome, race.targets),
        _ => default(),
    };
    let left = race.left.or(race.cut);
    view_model.set_if_neq(RaceHudViewModel {
        gate,
        left: left
            .map(|left| {
                let left = format!("{:.1}", left.max(0.0));
                let due = match entry.0.kind {
                    RaceKind::Train => Some("race.hud.train_due"),
                    RaceKind::Duel => Some("race.hud.ghost_due"),
                    RaceKind::Signal => Some("race.hud.ghost_due"),
                    RaceKind::Spotlight => Some("race.hud.dark_left"),
                    _ => None,
                };
                if let Some(due) = due {
                    strings.plain(due, &[("seconds", CarbonInline::text(left))])
                } else if race.cut.is_some() {
                    strings.plain("race.hud.cut", &[("seconds", CarbonInline::text(left))])
                } else {
                    left
                }
            })
            .unwrap_or_default(),
        hurry: left.is_some_and(|left| left < HURRY),
        clock: race_time(race.clock),
        place,
        bearing,
        call,
        result,
    });
}

fn result(
    strings: &CarbonStrings,
    outcome: &RaceOutcome,
    targets: Option<[f32; 3]>,
) -> [String; 4] {
    let time = |seconds: f32| CarbonInline::text(race_time(seconds));
    let headline = match outcome.time {
        None if outcome.loss == Loss::Last => strings.plain(
            "race.result.out",
            &[
                ("place", number(outcome.place)),
                ("field", number(outcome.field)),
            ],
        ),
        None => strings.text(match outcome.loss {
            Loss::Train => "race.result.train_first",
            Loss::Caught => "race.result.caught",
            Loss::OffTracks => "race.result.off_tracks",
            Loss::LeftBehind => "race.result.left_behind",
            Loss::Ghost => "race.result.ghost_first",
            Loss::Shelled => "race.result.shelled",
            Loss::Blown => "race.result.blown",
            Loss::Dark => "race.result.dark",
            Loss::Boxed => "race.result.boxed",
            Loss::Shot => "race.result.shot",
            Loss::Rammed => "race.result.rammed",
            Loss::Landed => "race.result.landed",
            _ => "race.result.out_of_time",
        }),
        Some(_) if outcome.field > 1 => strings.plain(
            "race.result.place",
            &[
                ("place", number(outcome.place)),
                ("field", number(outcome.field)),
            ],
        ),
        Some(_) => strings.text("race.result.finished"),
    };
    let taken = outcome.time.map_or_else(
        || strings.text("race.result.no_time"),
        |taken| strings.plain("race.result.time", &[("time", time(taken))]),
    );
    let mut medal = outcome.medal.map_or_else(
        || strings.text("race.result.no_medal"),
        |medal| {
            let name = CarbonInline::text(medal_name(strings, medal));
            strings.plain("race.result.medal", &[("medal", name)])
        },
    );
    if let Some([gold, silver, bronze]) = targets {
        medal.push('\n');
        medal.push_str(&strings.plain(
            "race.result.targets",
            &[
                ("gold", time(gold)),
                ("silver", time(silver)),
                ("bronze", time(bronze)),
            ],
        ));
    }
    let best = match outcome.best {
        _ if outcome.record => strings.text("race.result.record"),
        Some(best) => strings.plain("race.best", &[("time", time(best))]),
        None => strings.text("race.no_best"),
    };
    [headline, taken, medal, best]
}

pub(crate) fn race_hud_projection(
    view_model: Res<RaceHudViewModel>,
    theme: Res<CarbonTheme>,
    added: Query<(), Or<(Added<RacePart>, Added<ResultText>)>>,
    mut parts: Query<(&RacePart, &mut Text, &mut Node, &mut TextColor), Without<ResultText>>,
    mut results: Query<(&ResultText, &mut Text), Without<RacePart>>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let write = |text: &mut Mut<Text>, next: &String| {
        if text.0 != *next {
            text.0.clone_from(next);
        }
    };
    for (part, mut text, mut node, mut color) in &mut parts {
        let next = match part {
            RacePart::Gate => &view_model.gate,
            RacePart::Left => &view_model.left,
            RacePart::Clock => &view_model.clock,
            RacePart::Place => &view_model.place,
            RacePart::Bearing => &view_model.bearing,
            RacePart::Call => &view_model.call,
        };
        write(&mut text, next);
        // An empty line leaves no gap in the row.
        show_node(&mut node, !next.is_empty());
        if *part == RacePart::Left {
            let wanted = if view_model.hurry {
                theme.danger
            } else {
                theme.ink
            };
            color.set_if_neq(TextColor(wanted));
        }
    }
    for (line, mut text) in &mut results {
        write(&mut text, &view_model.result[*line as usize]);
    }
}
