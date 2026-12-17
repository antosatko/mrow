//! The race screen's ViewModel: the list of races with the player's best
//! results, what the chosen race is like, and the player's own race being set
//! up; its button observers and projection. The scene is in
//! `screens/races.rs`.

use bevy::{prelude::*, ui_widgets::Activate};
use mrow_ui::{CarbonInline, CarbonStrings, CarbonTab};

use crate::{forecast::weather_name, gun_building::utility_name, strings::number};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameStartMode,
    race::{
        CHALLENGES, Challenge, CustomRace, Medal, NoCourse, RaceCar, RaceEntry, RaceKind,
        RaceRecords, race_seed,
    },
    weather::WeatherKind,
};

/// Rows of the list: the premade races, then the player's own.
pub(crate) const RACE_ROWS: usize = CHALLENGES.len() + 1;
/// Lengths a race of one's own can have, in kilometres.
pub(crate) const LENGTHS: [f32; 4] = [1.5, 3.0, 5.0, 8.0];
pub(crate) const RIVALS: [u8; 4] = [0, 3, 5, 7];

/// What the buttons of the race screen do.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) enum RaceButton {
    /// Choose the race in this row.
    Row(usize),
    // The rest set up the player's own race.
    Kind(RaceKind),
    Length(f32),
    Rivals(u8),
    Weather(WeatherKind),
    Utility(bool),
    NewWorld,
}

impl Default for RaceButton {
    fn default() -> Self {
        Self::Row(0)
    }
}

/// Text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RaceText {
    #[default]
    Title,
    Row(usize),
    Description,
    Course,
    Goal,
    Car,
    Utilities,
    Rivals,
    Weather,
    Best,
    World,
}

/// Parts shown only for some races.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RaceSection {
    /// Setting up the player's own race.
    #[default]
    Custom,
    /// The way on: to the start, or to the garage first.
    Start,
    SetUpCar,
    /// The chosen race could not be laid out.
    NoCourse,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct RacesViewModel {
    chosen: Option<Challenge>,
    no_course: bool,
    rows: Vec<String>,
    texts: Vec<(RaceText, String)>,
}

pub(crate) const fn mode_name(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Survival => "mode.survival.name",
        GameMode::Race => "mode.race.name",
        GameMode::Zen => "mode.zen.name",
    }
}

/// `1:23.4`
pub(crate) fn race_time(seconds: f32) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

pub(crate) fn medal_name(strings: &CarbonStrings, medal: Medal) -> String {
    strings.text(&format!("race.medal.{}", medal.key()))
}

pub(crate) fn race_name(strings: &CarbonStrings, race: &Challenge) -> String {
    strings.text(&format!("race.{}.name", race.id))
}

fn best(strings: &CarbonStrings, records: &RaceRecords, race: &Challenge) -> Option<String> {
    let record = records.get(race.id)?;
    let time = CarbonInline::text(race_time(record.time));
    Some(match record.medal {
        Some(medal) => strings.plain(
            "race.best_medal",
            &[
                ("time", time),
                ("medal", CarbonInline::text(medal_name(strings, medal))),
            ],
        ),
        None => strings.plain("race.best", &[("time", time)]),
    })
}

pub(crate) fn sync_races_view_model(
    entry: Res<RaceEntry>,
    custom: Res<CustomRace>,
    records: Res<RaceRecords>,
    no_course: Res<NoCourse>,
    strings: Res<CarbonStrings>,
    mut view_model: ResMut<RacesViewModel>,
) {
    let race = entry.0;
    let rows = CHALLENGES
        .iter()
        .chain([&custom.0])
        .map(|race| {
            let name = race_name(&strings, race);
            match best(&strings, &records, race) {
                Some(best) => format!("{name}   {best}"),
                None => name,
            }
        })
        .collect();
    let text = |value: String| CarbonInline::text(value);
    let kilometres = text(format!("{:.1}", race.length / 1000.0));
    let (car, utilities) = match race.car {
        RaceCar::Given { build, utilities } => {
            let names: Vec<String> = utilities
                .iter()
                .map(|utility| utility_name(&strings, *utility))
                .collect();
            let model = strings.text(&format!("garage.model.{}", build.model.key()));
            (
                strings.plain("race.car_given", &[("car", text(model))]),
                (!names.is_empty()).then(|| names.join(", ")),
            )
        }
        RaceCar::Own { utility } => (
            strings.text("race.car_own"),
            utility.then(|| strings.text("race.utility_own")),
        ),
    };
    let utilities = utilities.map_or_else(
        || strings.text("race.no_utilities"),
        |names| strings.plain("race.utilities", &[("names", text(names))]),
    );
    let goal = match (race.kind, race.rivals) {
        (RaceKind::TimedRun, _) => "race.goal.timed",
        (RaceKind::CrossCountry, _) => "race.goal.cross-country",
        (RaceKind::RoadRace, _) => "race.goal.road",
    };
    let rivals = if race.rivals == 0 {
        strings.text("race.rivals_none")
    } else {
        strings.plain("race.rivals", &[("count", number(race.rivals))])
    };
    let sky = weather_name(&strings, race.weather);
    let texts = vec![
        (RaceText::Title, race_name(&strings, &race)),
        (
            RaceText::Description,
            strings.text(&format!("race.{}.description", race.id)),
        ),
        (RaceText::Goal, strings.text(goal)),
        (
            RaceText::Course,
            strings.plain("race.course", &[("distance", kilometres)]),
        ),
        (RaceText::Car, car),
        (RaceText::Utilities, utilities),
        (RaceText::Rivals, rivals),
        (
            RaceText::Weather,
            strings.plain("race.weather", &[("weather", text(sky))]),
        ),
        (
            RaceText::Best,
            best(&strings, &records, &race).unwrap_or_else(|| {
                let key = if race.is_custom() {
                    "race.unrecorded"
                } else {
                    "race.no_best"
                };
                strings.text(key)
            }),
        ),
        (
            RaceText::World,
            strings.plain("race.world", &[("seed", number(race.seed))]),
        ),
    ];
    view_model.set_if_neq(RacesViewModel {
        chosen: Some(race),
        no_course: no_course.0,
        rows,
        texts,
    });
}

pub(crate) fn races_projection(
    view_model: Res<RacesViewModel>,
    added: Query<(), Or<(Added<RaceText>, Added<RaceButton>, Added<RaceSection>)>>,
    mut texts: Query<(&RaceText, &mut Text)>,
    mut tabs: Query<(&RaceButton, &mut CarbonTab)>,
    mut sections: Query<(&RaceSection, &mut Node, &mut Visibility)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let Some(race) = view_model.chosen else {
        return;
    };
    for (kind, mut text) in &mut texts {
        let next = match kind {
            RaceText::Row(row) => view_model.rows.get(*row),
            _ => view_model
                .texts
                .iter()
                .find(|(text, _)| text == kind)
                .map(|(_, value)| value),
        };
        if let Some(next) = next
            && text.0 != *next
        {
            text.0.clone_from(next);
        }
    }
    for (button, mut tab) in &mut tabs {
        let selected = match *button {
            RaceButton::Row(row) => match CHALLENGES.get(row) {
                Some(premade) => premade.id == race.id,
                None => race.is_custom(),
            },
            RaceButton::Kind(kind) => race.kind == kind,
            RaceButton::Length(kilometres) => race.length == kilometres * 1000.0,
            RaceButton::Rivals(count) => race.rivals == count,
            RaceButton::Weather(kind) => race.weather == kind,
            RaceButton::Utility(utility) => race.car == RaceCar::Own { utility },
            RaceButton::NewWorld => false,
        };
        tab.set_if_neq(CarbonTab { selected });
    }
    let own = matches!(race.car, RaceCar::Own { .. });
    for (section, mut node, mut visibility) in &mut sections {
        let shown = match section {
            RaceSection::Custom => race.is_custom(),
            RaceSection::Start => !own,
            RaceSection::SetUpCar => own,
            RaceSection::NoCourse => view_model.no_course,
        };
        // Hidden as well, so the keyboard skips it.
        let (display, visible) = if shown {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        if node.display != display {
            node.display = display;
        }
        visibility.set_if_neq(visible);
    }
}

pub(crate) fn activate_race_button(
    activate: On<Activate>,
    buttons: Query<&RaceButton>,
    mut entry: ResMut<RaceEntry>,
    mut custom: ResMut<CustomRace>,
    mut no_course: ResMut<NoCourse>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    no_course.0 = false;
    let race = &mut custom.0;
    match *button {
        RaceButton::Row(row) => {
            if let Some(premade) = CHALLENGES.get(row) {
                entry.0 = *premade;
                return;
            }
        }
        RaceButton::Kind(kind) => race.kind = kind,
        RaceButton::Length(kilometres) => race.length = kilometres * 1000.0,
        RaceButton::Rivals(count) => race.rivals = count,
        RaceButton::Weather(kind) => race.weather = kind,
        RaceButton::Utility(utility) => race.car = RaceCar::Own { utility },
        RaceButton::NewWorld => race.seed = race_seed(),
    }
    if race.seed == 0 {
        race.seed = race_seed();
    }
    entry.0 = *race;
}

/// To the start, for a race that brings its car.
pub(crate) fn start_race(
    _activate: On<Activate>,
    mut start_mode: ResMut<GameStartMode>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    *start_mode = GameStartMode::NewGame;
    next_state.set(AppState::Loading);
}
