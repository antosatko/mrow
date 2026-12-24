//! The weather: spells of clear sky, cloud, fog, rain and storms that follow
//! each other over a drive. The order and lengths come from the world seed
//! and the time driven, so a forecast is always right. A forecast station can
//! also move the time on and choose the weather for a while. `Look` is how the
//! weather is right now, eased between spells; `environment/` draws it.

use avian3d::prelude::{Physics, PhysicsTime};
use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameplaySet,
    day::{self, Day},
    shops::NearbyPlace,
    terrain::{SiteKind, SplitMix, Terrain},
    ui_stack::{UiLayer, UiStack},
};

/// Shortest and longest spell, in seconds. The first one is always clear.
const SPELL: (f32, f32) = (80.0, 210.0);
/// How many times longer clear spells last, so most of a drive is sunny.
const CLEAR: f32 = 2.0;
/// Seconds one kind of weather takes to turn into another.
const CHANGE: f32 = 22.0;
/// Seconds rain takes to wet the ground, and the ground to dry.
const SOAK: f32 = 15.0;
const DRY: f32 = 60.0;
/// Seconds that weather chosen at a forecast station stays.
pub(crate) const CHOSEN: f32 = 2.0 * day::HOUR;
/// Hours the sky catches up by in a second when the time is moved on, and how
/// much faster than in play the weather changes meanwhile.
const SWEEP: f32 = 7.0;
const RUSH: f32 = 12.0;
/// Spells a forecast covers, the current one included.
pub const FORECAST: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeatherKind {
    #[default]
    Clear,
    Cloudy,
    Fog,
    Rain,
    Storm,
}

impl WeatherKind {
    pub const ALL: [Self; 5] = [
        Self::Clear,
        Self::Cloudy,
        Self::Fog,
        Self::Rain,
        Self::Storm,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Cloudy => "cloudy",
            Self::Fog => "fog",
            Self::Rain => "rain",
            Self::Storm => "storm",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    const fn look(self) -> Look {
        let [cloud, gloom, haze, rain, storm] = match self {
            Self::Clear => [0.0, 0.0, 0.0, 0.0, 0.0],
            Self::Cloudy => [0.7, 0.25, 0.06, 0.0, 0.0],
            Self::Fog => [0.7, 0.3, 1.0, 0.0, 0.0],
            Self::Rain => [1.0, 0.6, 0.35, 0.6, 0.0],
            Self::Storm => [1.0, 0.85, 0.45, 1.0, 1.0],
        };
        Look {
            cloud,
            gloom,
            haze,
            rain,
            storm,
        }
    }

    /// What may follow, with the chance of each.
    const fn next(self) -> &'static [(Self, f32)] {
        match self {
            Self::Clear => &[(Self::Cloudy, 0.75), (Self::Fog, 0.25)],
            Self::Cloudy => &[(Self::Clear, 0.6), (Self::Rain, 0.3), (Self::Storm, 0.1)],
            Self::Fog => &[(Self::Clear, 0.75), (Self::Cloudy, 0.25)],
            Self::Rain => &[
                (Self::Clear, 0.45),
                (Self::Cloudy, 0.3),
                (Self::Storm, 0.15),
                (Self::Fog, 0.1),
            ],
            Self::Storm => &[(Self::Cloudy, 0.6), (Self::Rain, 0.4)],
        }
    }
}

/// How the weather looks, each part from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// How much of the sky clouds cover beyond a fair day's.
    pub cloud: f32,
    /// How much daylight they take.
    pub gloom: f32,
    pub haze: f32,
    /// Rain, or snow high up.
    pub rain: f32,
    /// Lightning.
    pub storm: f32,
}

impl Look {
    /// How far raiders see, as a share of a clear day's: fog and rain hide
    /// the player.
    pub(crate) fn sight(&self) -> f32 {
        1.0 - 0.55 * self.haze - 0.15 * self.rain
    }

    /// The same for how far they hear, over the noise of the rain.
    pub(crate) fn hearing(&self) -> f32 {
        1.0 - 0.45 * self.rain
    }

    fn approach(&mut self, target: Self, step: f32) {
        for (now, then) in [
            (&mut self.cloud, target.cloud),
            (&mut self.gloom, target.gloom),
            (&mut self.haze, target.haze),
            (&mut self.rain, target.rain),
            (&mut self.storm, target.storm),
        ] {
            *now += (then - *now).clamp(-step, step);
        }
    }
}

/// One stretch of weather, in seconds of driving since the world's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spell {
    pub kind: WeatherKind,
    pub start: f32,
    pub end: f32,
}

/// Every spell of a world, from its start.
fn spells(seed: u32) -> impl Iterator<Item = Spell> {
    let length = |rng: &mut SplitMix, kind: WeatherKind| {
        let times = if kind == WeatherKind::Clear {
            CLEAR
        } else {
            1.0
        };
        times * (SPELL.0 + rng.unit() * (SPELL.1 - SPELL.0))
    };
    let mut rng = SplitMix::new(seed ^ 0x3EA7_4E12, IVec2::ZERO);
    let first = Spell {
        kind: WeatherKind::Clear,
        start: 0.0,
        end: length(&mut rng, WeatherKind::Clear),
    };
    std::iter::successors(Some(first), move |last| {
        let mut pick = rng.unit();
        let choices = last.kind.next();
        let kind = choices
            .iter()
            .find(|(_, chance)| {
                pick -= chance;
                pick < 0.0
            })
            .map_or(choices[0].0, |(kind, _)| *kind);
        Some(Spell {
            kind,
            start: last.end,
            end: last.end + length(&mut rng, kind),
        })
    })
}

/// What a save keeps of the weather.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherClock {
    /// Seconds driven in this world.
    pub now: f32,
    /// The player has heard the forecast up to this time.
    pub heard: f32,
    /// Hours the time was moved on at forecast stations.
    pub skipped: f32,
    /// Weather chosen at one, and when it ends.
    pub chosen: Option<(WeatherKind, f32)>,
}

impl WeatherClock {
    /// Hours since the midnight before the world's start.
    fn hours(&self) -> f32 {
        day::START + self.now / day::HOUR + self.skipped
    }
}

/// What the player asks of a forecast station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SkyRequest {
    /// Moves the time on to this hour.
    Hour(f32),
    Weather(WeatherKind),
}

/// Requests of the forecast window.
#[derive(Resource, Debug, Default)]
pub struct SkyRequests(pub Vec<SkyRequest>);

#[derive(Resource, Debug, Default)]
pub struct Weather {
    pub clock: WeatherClock,
    /// Set by the drive's rules or the console in place of the spell due now.
    forced: Option<WeatherKind>,
    /// Weather that a fight brings with it, over all else while it lasts.
    haunt: Option<WeatherKind>,
    /// An hour set by the console, at which the day stands still.
    pub(crate) fixed_hour: Option<f32>,
    /// Hours the sky is still behind the clock.
    lag: f32,
    look: Look,
    /// How wet the ground is, from 0 to 1.
    wet: f32,
}

impl Weather {
    /// The weather at `clock`, or the one that always stays, already settled
    /// in.
    pub(crate) fn start(clock: WeatherClock, seed: u32, always: Option<WeatherKind>) -> Self {
        let mut weather = Self {
            clock,
            forced: always,
            ..default()
        };
        weather.look = weather.kind(seed).look();
        weather.wet = weather.soaking();
        weather
    }

    /// Dries the ground again, for a race run anew.
    pub(crate) fn restart(&mut self) {
        self.wet = self.soaking();
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// The light of the hour. The day goes by with the clock.
    pub(crate) fn day(&self) -> Day {
        Day::at(self.hour())
    }

    /// The hour the sky shows, 0 to 24.
    pub fn hour(&self) -> f32 {
        self.fixed_hour
            .unwrap_or_else(|| (self.clock.hours() - self.lag).rem_euclid(24.0))
    }

    /// Days since the world's start.
    pub fn today(&self) -> u32 {
        (self.clock.hours() / 24.0) as u32
    }

    /// Nights since the world's start, each from noon to noon.
    pub(crate) fn tonight(&self) -> u32 {
        ((self.clock.hours() + 12.0) / 24.0) as u32
    }

    /// Keeps one kind of weather, or lets it change again.
    pub(crate) fn force(&mut self, kind: Option<WeatherKind>) {
        self.forced = kind;
        self.clock.chosen = None;
    }

    /// Lets a fight bring its own weather, or gives the sky back.
    pub(crate) fn haunt(&mut self, kind: Option<WeatherKind>) {
        self.haunt = kind;
    }

    fn grant(&mut self, request: SkyRequest) {
        match request {
            SkyRequest::Hour(hour) => {
                let on = (hour - self.clock.hours()).rem_euclid(24.0);
                self.fixed_hour = None;
                self.clock.skipped += on;
                self.lag += on;
            }
            SkyRequest::Weather(kind) => {
                self.clock.chosen = Some((kind, self.clock.now + CHOSEN));
            }
        }
    }

    /// The weather chosen at a station, while it lasts.
    fn chosen(&self) -> Option<Spell> {
        let (kind, end) = self.clock.chosen?;
        let start = self.clock.now;
        (end > start).then_some(Spell { kind, start, end })
    }

    pub fn wet(&self) -> f32 {
        self.wet
    }

    /// The current spell and those after it.
    pub fn forecast(&self, seed: u32) -> impl Iterator<Item = Spell> {
        let chosen = self.chosen();
        let from = chosen.map_or(self.clock.now, |spell| spell.end);
        let due = spells(seed)
            .skip_while(move |spell| spell.end <= from)
            .map(move |spell| Spell {
                start: spell.start.max(from),
                ..spell
            });
        chosen.into_iter().chain(due).take(FORECAST)
    }

    /// The next change, if the player has heard the forecast for it.
    pub fn known_change(&self, seed: u32) -> Option<Spell> {
        let next = self.forecast(seed).nth(1)?;
        (next.start <= self.clock.heard).then_some(next)
    }

    fn kind(&self, seed: u32) -> WeatherKind {
        self.haunt
            .or(self.chosen().map(|spell| spell.kind))
            .or(self.forced)
            .or_else(|| self.forecast(seed).next().map(|spell| spell.kind))
            .unwrap_or_default()
    }

    /// How wet this rain makes the ground in the end.
    fn soaking(&self) -> f32 {
        (self.look.rain * 1.4).min(1.0)
    }
}

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Weather>()
            .init_resource::<SkyRequests>()
            .add_systems(
                Update,
                (
                    (run_station, hear_forecast)
                        .chain()
                        .in_set(GameplaySet::Input),
                    change_weather.in_set(GameplaySet::Simulation),
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn change_weather(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    ui: Res<UiStack>,
    terrain: Res<Terrain>,
    mut weather: ResMut<Weather>,
) {
    let mut dt = time.delta_secs();
    if weather.lag > 0.0 {
        weather.lag = (weather.lag - SWEEP * dt).max(0.0);
    }
    if !physics.is_paused() {
        weather.clock.now += dt;
    } else if ui.contains(UiLayer::Forecast) {
        // The sky follows what is chosen, behind the window.
        dt *= RUSH;
    } else {
        return;
    }
    let target = weather.kind(terrain.seed).look();
    weather.look.approach(target, dt / CHANGE);
    let soaking = weather.soaking();
    weather.wet += (soaking - weather.wet).clamp(-dt / DRY, dt / SOAK);
}

fn at_station(nearby: &NearbyPlace) -> bool {
    (nearby.0.as_ref()).is_some_and(|place| place.kind == SiteKind::Station)
}

/// Carries out what the forecast window asks for.
fn run_station(
    nearby: Res<NearbyPlace>,
    mut requests: ResMut<SkyRequests>,
    mut weather: ResMut<Weather>,
) {
    if requests.0.is_empty() {
        return;
    }
    for request in std::mem::take(&mut requests.0) {
        if at_station(&nearby) {
            weather.grant(request);
        }
    }
}

/// Reading a station's forecast makes it known until it runs out.
fn hear_forecast(
    ui: Res<UiStack>,
    nearby: Res<NearbyPlace>,
    terrain: Res<Terrain>,
    mut weather: ResMut<Weather>,
) {
    if !ui.contains(UiLayer::Forecast) || !at_station(&nearby) {
        return;
    }
    let last = weather.forecast(terrain.seed).last();
    if let Some(last) = last
        && weather.clock.heard < last.start
    {
        weather.clock.heard = last.start;
    }
}
