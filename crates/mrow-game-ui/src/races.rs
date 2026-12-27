//! The race screen's ViewModel: the list of races with the player's best
//! results, what the chosen race is like, and the player's own race being set
//! up; its button observers and projection. The scene is in
//! `screens/races.rs`.

use bevy::{
    feathers::controls::NumberInputValue,
    prelude::*,
    ui_widgets::{Activate, ValueChange},
};
use mrow_ui::{
    CarbonInline, CarbonReferenceIndex, CarbonReveal, CarbonRichText, CarbonStrings, CarbonTab,
    set_display,
};

use crate::{forecast::weather_name, gun_building::utility_name, strings::binding_label};
use mrow_core::state::AppState;
use mrow_gameplay::{
    GameMode, GameStartMode,
    controls::Keybinds,
    race::{
        CHALLENGES, Challenge, CustomRace, Medal, NoCourse, RaceCar, RaceEntry, RaceKind, RacePick,
        RaceRecords, RaceSketch, RaceWorlds, SeekWorld, custom_of, provided, race_seed,
    },
    vehicle::VehicleModel,
    weather::WeatherKind,
};

/// Rows of the list: the premade races, then the player's own.
pub(crate) const RACE_ROWS: usize = CHALLENGES.len() + 1;
/// Lengths a race of one's own can have, in kilometres.
pub(crate) const LENGTHS: [f32; 4] = [1.5, 3.0, 5.0, 8.0];
pub(crate) const RIVALS: [u8; 4] = [0, 3, 5, 7];

/// The hours to choose from: any, dawn, noon, dusk and night.
pub(crate) const HOURS: [Option<f32>; 5] = [None, Some(6.5), Some(12.0), Some(19.0), Some(23.5)];

/// Whose car the player's own race is driven with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CarFrom {
    Race,
    Choice,
    Garage,
}

impl CarFrom {
    pub(crate) const ALL: [Self; 3] = [Self::Race, Self::Choice, Self::Garage];

    const fn of(car: &RaceCar) -> Self {
        match car {
            RaceCar::Given { .. } => Self::Race,
            RaceCar::Picked => Self::Choice,
            RaceCar::Own { .. } => Self::Garage,
        }
    }
}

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
    /// Whose car it is driven with.
    Brings(CarFrom),
    /// The hour it starts at, or that of any drive.
    Hour(Option<f32>),
    /// The model to take, where the race lets the player pick.
    Car(VehicleModel),
    NewWorld,
    /// One of the worlds raced in before.
    Recent(usize),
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
    /// How it is lost, if it can be, and what earns the medals.
    Lose,
    Medals,
    Car,
    Utilities,
    Rivals,
    Weather,
    Best,
    /// What the marks on the map mean.
    Legend,
    /// How high the course goes.
    Heights,
    /// The seed of a world raced in before.
    Recent(usize),
}

/// One of the bars that show how high the course goes.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct HeightBar(pub(crate) usize);

/// The least metres the tallest bar stands for, so flat ones look flat.
const LEAST_RISE: f32 = 60.0;

/// The picture of the course.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct RaceMapFace;

/// The number input with the world's seed.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct SeedInput;

/// Parts shown only for some races.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RaceSection {
    /// Setting up the player's own race.
    #[default]
    Custom,
    /// What only some kinds of the player's own race leave open.
    Lengths,
    Rivals,
    Brings,
    Utility,
    Hours,
    /// Picking a model.
    Cars,
    /// The worlds raced in before, and one of them.
    Recents,
    Recent(usize),
    /// The way on: to the start, or to the garage first.
    Start,
    SetUpCar,
    /// The chosen race could not be laid out.
    NoCourse,
    /// Its map is still being worked out.
    Drawing,
    /// How high the course goes is known.
    Heights,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct RacesViewModel {
    pub(crate) chosen: Option<Challenge>,
    pick: VehicleModel,
    no_course: bool,
    map: Option<Handle<Image>>,
    drawing: bool,
    /// Heights along the course, as shares of the tallest bar.
    heights: Vec<f32>,
    rows: Vec<String>,
    texts: Vec<(RaceText, String)>,
    lines: Vec<(RaceText, CarbonRichText)>,
    /// Seeds of worlds raced in before, the latest first.
    recent: Vec<u32>,
}

pub(crate) const fn mode_name(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Adventure => "mode.adventure.name",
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
    let record = records.get(race)?;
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_races_view_model(
    entry: Res<RaceEntry>,
    custom: Res<CustomRace>,
    records: Res<RaceRecords>,
    worlds: Res<RaceWorlds>,
    no_course: Res<NoCourse>,
    sketch: Res<RaceSketch>,
    pick: Res<RacePick>,
    keybinds: Res<Keybinds>,
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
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
    let rich = |key: &str, args: &[(&str, CarbonInline)]| strings.rich(key, &index, &reveal, args);
    let emphasis = |value: String| CarbonInline::emphasis(&value);
    let (car, utilities) = match race.car {
        RaceCar::Given { build, utilities } => {
            let names: Vec<String> = utilities
                .iter()
                .map(|utility| {
                    let name = utility_name(&strings, *utility);
                    let key = keybinds.bindings(utility.slot().action())[0];
                    match key.map(|key| binding_label(&strings, key)) {
                        Some(key) => format!("{name} ({key})"),
                        None => name,
                    }
                })
                .collect();
            let model = strings.text(&match build.custom {
                Some(_) => {
                    // The player's own race may bring the car of a premade one.
                    let like = CHALLENGES.iter().find(|other| other.car == race.car);
                    format!("race.car.{}", like.map_or(race.id, |like| like.id))
                }
                None => format!("garage.model.{}", build.model.key()),
            });
            (
                rich("race.car_given", &[("car", emphasis(model))]),
                (!names.is_empty()).then(|| names.join(", ")),
            )
        }
        RaceCar::Picked => (
            rich(&format!("race.car_picked.{}", pick.0.key()), &[]),
            None,
        ),
        RaceCar::Own { utility } => (
            rich("race.car_own", &[]),
            utility.then(|| strings.text("race.utility_own")),
        ),
    };
    let utilities = utilities.map_or_else(
        || rich("race.no_utilities", &[]),
        |names| rich("race.utilities", &[("names", emphasis(names))]),
    );
    let goal = match race.kind {
        RaceKind::TimedRun => "race.goal.timed",
        RaceKind::CrossCountry => "race.goal.cross-country",
        RaceKind::RoadRace => "race.goal.road",
        RaceKind::Circuit => "race.goal.circuit",
        RaceKind::LastCar => "race.goal.last-car",
        RaceKind::Train => "race.goal.train",
        RaceKind::Chased => "race.goal.chased",
        RaceKind::Stowaway => "race.goal.stowaway",
        RaceKind::Duel => "race.goal.duel",
        RaceKind::Spotlight => "race.goal.spotlight",
        RaceKind::Tank => "race.goal.tank",
        RaceKind::Hounds => "race.goal.hounds",
        RaceKind::Harvest => "race.goal.harvest",
        RaceKind::Signal => "race.goal.signal",
        RaceKind::Downhill => "race.goal.downhill",
        RaceKind::Glide => "race.goal.glide",
        RaceKind::Coast => "race.goal.coast",
        RaceKind::Skips => "race.goal.skips",
        RaceKind::Armed => "race.goal.armed",
        RaceKind::Relay => "race.goal.relay",
        RaceKind::Journey => "race.goal.journey",
        RaceKind::NoBrakes => "race.goal.no_brakes",
    };
    let rivals = if race.rivals == 0 {
        rich("race.rivals_none", &[])
    } else {
        rich(
            "race.rivals",
            &[("count", emphasis(race.rivals.to_string()))],
        )
    };
    let lose = match race.kind {
        RaceKind::TimedRun => "race.lose.timed",
        RaceKind::LastCar => "race.lose.last-car",
        RaceKind::Train => "race.lose.train",
        RaceKind::Chased => "race.lose.chased",
        RaceKind::Stowaway => "race.lose.stowaway",
        RaceKind::Duel => "race.lose.duel",
        RaceKind::Spotlight => "race.lose.spotlight",
        RaceKind::Hounds => "race.lose.hounds",
        RaceKind::Tank => "race.lose.tank",
        RaceKind::Harvest => "race.lose.harvest",
        RaceKind::Signal => "race.lose.signal",
        RaceKind::NoBrakes => "race.lose.no_brakes",
        RaceKind::Glide => "race.lose.glide",
        _ => "race.lose.none",
    };
    let medals = if race.kind == RaceKind::Stowaway {
        "race.medals.roof"
    } else if race.kind == RaceKind::Spotlight {
        "race.medals.dark"
    } else if race.kind == RaceKind::Harvest {
        "race.medals.whole"
    } else if !race.ranked() {
        "race.medals.time"
    } else {
        "race.medals.place"
    };
    let legend = match race.kind {
        RaceKind::Duel => "race.map.legend_ghost",
        RaceKind::Signal => "race.map.legend_ships",
        RaceKind::Spotlight => "race.map.legend_hidden",
        RaceKind::Harvest => "race.map.legend_fields",
        _ => "race.map.legend",
    };
    let facts = sketch.facts.as_ref();
    let length = facts.map_or(race.length, |facts| facts.length);
    let kilometres = emphasis(format!("{:.1}", length / 1000.0));
    let targets = (facts.and_then(|facts| facts.targets)).filter(|_| medals != "race.medals.place");
    let medals = match targets {
        Some(targets) => {
            let [gold, silver, bronze] = targets.map(|time| emphasis(race_time(time)));
            let times = [("gold", gold), ("silver", silver), ("bronze", bronze)];
            rich(&format!("{medals}_times"), &times)
        }
        None => rich(medals, &[]),
    };
    let heights = facts.map_or(&[][..], |facts| &facts.heights);
    let low = heights.iter().copied().fold(f32::INFINITY, f32::min);
    let high = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let rise = (high - low).max(LEAST_RISE);
    let bars = heights.iter().map(|height| (height - low) / rise).collect();
    let climbs = if heights.is_empty() {
        CarbonRichText::default()
    } else {
        let metres = |height: f32| emphasis(format!("{height:.0}"));
        rich(
            "race.heights",
            &[("low", metres(low)), ("high", metres(high))],
        )
    };
    let sky = emphasis(weather_name(&strings, race.weather));
    let best = match records.get(&race) {
        Some(record) => {
            let time = emphasis(race_time(record.time));
            match record.medal {
                Some(medal) => {
                    let medal = emphasis(medal_name(&strings, medal));
                    rich("race.best_medal", &[("time", time), ("medal", medal)])
                }
                None => rich("race.best", &[("time", time)]),
            }
        }
        None if race.is_custom() => rich("race.unrecorded", &[]),
        None => rich("race.no_best", &[]),
    };
    let lines = vec![
        (
            RaceText::Description,
            rich(&format!("race.{}.description", race.id), &[]),
        ),
        (RaceText::Goal, rich(goal, &[])),
        (RaceText::Lose, rich(lose, &[])),
        (RaceText::Medals, medals),
        (
            RaceText::Course,
            if race.kind == RaceKind::Harvest {
                rich("race.fields", &[])
            } else if race.kind == RaceKind::LastCar {
                rich("race.loop", &[("distance", kilometres)])
            } else if race.kind.laps() {
                let laps = emphasis(race.laps.to_string());
                rich("race.laps", &[("laps", laps), ("distance", kilometres)])
            } else {
                rich("race.course", &[("distance", kilometres)])
            },
        ),
        (RaceText::Car, car),
        (RaceText::Utilities, utilities),
        (RaceText::Rivals, rivals),
        (
            RaceText::Weather,
            match race.hour {
                Some(hour) => {
                    let minutes = (hour * 60.0).round() as u32;
                    let hour = emphasis(format!("{}:{:02}", minutes / 60, minutes % 60));
                    rich("race.weather_hour", &[("weather", sky), ("hour", hour)])
                }
                None => rich("race.weather", &[("weather", sky)]),
            },
        ),
        (RaceText::Best, best),
        (RaceText::Legend, rich(legend, &[])),
        (RaceText::Heights, climbs),
    ];
    let mut texts = vec![(RaceText::Title, race_name(&strings, &race))];
    let recent: Vec<u32> = (0..RaceWorlds::KEPT)
        .filter_map(|index| worlds.get(index))
        .collect();
    for (index, seed) in recent.iter().enumerate() {
        texts.push((RaceText::Recent(index), seed.to_string()));
    }
    view_model.set_if_neq(RacesViewModel {
        chosen: Some(race),
        pick: pick.0,
        no_course: no_course.0,
        map: sketch.image.clone(),
        drawing: sketch.drawing,
        heights: bars,
        rows,
        texts,
        lines,
        recent,
    });
}

pub(crate) fn races_projection(
    view_model: Res<RacesViewModel>,
    added: Query<
        (),
        Or<(
            Added<RaceText>,
            Added<RaceButton>,
            Added<RaceSection>,
            Added<RaceMapFace>,
        )>,
    >,
    mut texts: Query<(&RaceText, &mut Text), Without<CarbonRichText>>,
    mut lines: Query<(&RaceText, &mut CarbonRichText)>,
    mut tabs: Query<(&RaceButton, &mut CarbonTab)>,
    mut sections: Query<(&RaceSection, &mut Node, &mut Visibility)>,
    seeds: Query<(Entity, &NumberInputValue), With<SeedInput>>,
    mut maps: Query<(&mut ImageNode, &mut Visibility), (With<RaceMapFace>, Without<RaceSection>)>,
    mut bars: Query<(&HeightBar, &mut Node), Without<RaceSection>>,
    mut commands: Commands,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let Some(race) = view_model.chosen else {
        return;
    };
    let seed = NumberInputValue::I64(race.seed.into());
    for (entity, shown) in &seeds {
        if *shown != seed {
            commands.entity(entity).insert(seed);
        }
    }
    for (mut face, mut visibility) in &mut maps {
        visibility.set_if_neq(match &view_model.map {
            Some(map) => {
                face.image.clone_from(map);
                Visibility::Inherited
            }
            None => Visibility::Hidden,
        });
    }
    for (bar, mut node) in &mut bars {
        let share = view_model.heights.get(bar.0).copied().unwrap_or(0.0);
        let height = percent(6.0 + 94.0 * share);
        if node.height != height {
            node.height = height;
        }
    }
    for (kind, mut line) in &mut lines {
        if let Some((_, value)) = view_model.lines.iter().find(|(text, _)| text == kind)
            && *line != *value
        {
            line.clone_from(value);
        }
    }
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
            RaceButton::Brings(from) => CarFrom::of(&race.car) == from,
            RaceButton::Hour(hour) => race.hour == hour,
            RaceButton::Car(model) => view_model.pick == model,
            RaceButton::NewWorld => false,
            RaceButton::Recent(index) => view_model.recent.get(index) == Some(&race.seed),
        };
        tab.set_if_neq(CarbonTab { selected });
    }
    let own = matches!(race.car, RaceCar::Own { .. });
    for (section, mut node, mut visibility) in &mut sections {
        let shown = match section {
            RaceSection::Custom => race.is_custom(),
            RaceSection::Lengths => !race.kind.fixed_length(),
            RaceSection::Rivals => race.kind.has_rivals(),
            RaceSection::Brings => !race.kind.brings_car(),
            RaceSection::Utility => own,
            RaceSection::Hours => race.kind != RaceKind::Journey,
            RaceSection::Cars => race.car == RaceCar::Picked,
            RaceSection::Recents => !view_model.recent.is_empty(),
            RaceSection::Recent(index) => *index < view_model.recent.len(),
            RaceSection::Start => !own,
            RaceSection::SetUpCar => own,
            RaceSection::NoCourse => view_model.no_course,
            RaceSection::Drawing => view_model.drawing,
            RaceSection::Heights => !view_model.heights.is_empty(),
        };
        // Hidden as well, so the keyboard skips it.
        let (display, visible) = if shown {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        set_display(&mut node, display);
        visibility.set_if_neq(visible);
    }
}

pub(crate) fn activate_race_button(
    activate: On<Activate>,
    buttons: Query<&RaceButton>,
    mut entry: ResMut<RaceEntry>,
    mut custom: ResMut<CustomRace>,
    worlds: Res<RaceWorlds>,
    mut no_course: ResMut<NoCourse>,
    mut seek: ResMut<SeekWorld>,
    mut pick: ResMut<RacePick>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    if let RaceButton::Car(model) = *button {
        pick.0 = model;
        return;
    }
    no_course.0 = false;
    // A world that was asked for by its number stays.
    *seek = match button {
        RaceButton::Kind(_) | RaceButton::NewWorld => SeekWorld::MOST,
        _ => SeekWorld::default(),
    };
    let race = &mut custom.0;
    match *button {
        RaceButton::Row(row) => {
            if let Some(premade) = CHALLENGES.get(row) {
                entry.0 = *premade;
                return;
            }
        }
        RaceButton::Kind(kind) => {
            if race.kind != kind {
                *race = custom_of(kind, race.seed);
            }
        }
        RaceButton::Length(kilometres) => race.length = kilometres * 1000.0,
        // Without any, the player would be last at once.
        RaceButton::Rivals(0) if race.kind == RaceKind::LastCar => return,
        RaceButton::Rivals(count) => race.rivals = count,
        RaceButton::Weather(kind) => race.weather = kind,
        RaceButton::Utility(utility) => race.car = RaceCar::Own { utility },
        RaceButton::Brings(from) => {
            race.car = match from {
                CarFrom::Race => provided(race.kind),
                CarFrom::Choice => RaceCar::Picked,
                CarFrom::Garage => RaceCar::Own { utility: true },
            }
        }
        RaceButton::Hour(hour) => race.hour = hour,
        RaceButton::Car(_) => return,
        RaceButton::NewWorld => race.seed = race_seed(),
        RaceButton::Recent(index) => race.seed = worlds.get(index).unwrap_or(race.seed),
    }
    if race.seed == 0 {
        race.seed = race_seed();
    }
    entry.0 = *race;
}

/// The world the player types in.
pub(crate) fn type_seed(
    change: On<ValueChange<i64>>,
    mut entry: ResMut<RaceEntry>,
    mut custom: ResMut<CustomRace>,
    mut no_course: ResMut<NoCourse>,
    mut seek: ResMut<SeekWorld>,
) {
    let Ok(seed) = u32::try_from(change.value) else {
        return;
    };
    if seed == 0 || !entry.0.is_custom() {
        return;
    }
    // The input also reports the number it was given.
    if seed == custom.0.seed {
        return;
    }
    no_course.0 = false;
    *seek = SeekWorld::default();
    custom.0.seed = seed;
    entry.0 = custom.0;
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
