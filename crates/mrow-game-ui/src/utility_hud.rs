//! The HUD's utility cards, scrap count, the prompt at a place of interest,
//! where the guide leads, the cargo on board, a siege, and the next weather a forecast told of: their ViewModel and projection.

use bevy::prelude::*;
use mrow_ui::{CarbonInline, CarbonStrings, CarbonTheme};

use crate::{
    forecast::{duration, weather_name},
    gun_building::utility_name,
    shop::destination_label,
    strings::number,
};
use mrow_gameplay::{
    BodyPrompt, GameMode, Siege, SwampEvent,
    car::{Car, CarDamage},
    deliveries::Deliveries,
    navigation::{Goal, GuideState, Navigation},
    railways::KitPrompt,
    reefs::ReefPrompt,
    shops::{NearbyPlace, Scrap},
    terrain::{SiteKind, Terrain, Trade},
    transmitter::MastPrompt,
    ui_stack::UiStack,
    utilities::{Activation, Utilities, Utility, UtilitySlot, UtilitySlots},
    visits::Visits,
    weather::Weather,
};

/// Seconds the last earnings show beside the scrap count.
const GAIN_TIME: f32 = 2.5;

/// A part of the utility HUD the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UtilityPart {
    /// A slot's card, shown while something is fitted there.
    Card(usize),
    Name(usize),
    /// The slot's key, or that it works by itself.
    Key(usize),
    Charge(usize),
    #[default]
    Scrap,
    PromptBox,
    Prompt,
    /// The sight of a manned harpoon gun or of the winch, where the mode has
    /// no crosshair.
    Sight,
    GuideBox,
    /// Where the arrows on the road lead.
    Guide,
    CargoBox,
    /// What the car carries, how whole it is and how far it has to go.
    Cargo,
    SiegeBox,
    /// How the siege of the town goes.
    Siege,
    WeatherBox,
    /// The next weather, once a station has told of it.
    Weather,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Card {
    name: String,
    key: String,
    /// Charge left, in whole percent.
    charge: u8,
    on: bool,
    /// A press would do something.
    ready: bool,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct UtilityHudViewModel {
    cards: [Option<Card>; 2],
    /// Empty in modes without trade.
    scrap: String,
    prompt: Option<String>,
    sight: bool,
    guide: Option<String>,
    cargo: Option<String>,
    siege: Option<String>,
    weather: Option<String>,
}

/// The scrap last seen, and the earnings being shown.
#[derive(Debug, Default)]
pub(crate) struct Earnings {
    before: Option<u32>,
    gain: u32,
    left: f32,
}

impl Earnings {
    fn update(&mut self, scrap: u32, dt: f32) {
        self.left -= dt;
        let before = self.before.replace(scrap).unwrap_or(scrap);
        if scrap > before {
            // Wrecks in quick succession add up.
            let running = if self.left > 0.0 { self.gain } else { 0 };
            self.gain = running + scrap - before;
            self.left = GAIN_TIME;
        } else if scrap < before {
            self.left = 0.0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_utility_hud_view_model(
    time: Res<Time>,
    utilities: Res<Utilities>,
    slots: Res<UtilitySlots>,
    scrap: Res<Scrap>,
    (nearby, reefs, mast, kit, ghost): (
        Res<NearbyPlace>,
        Res<ReefPrompt>,
        Res<MastPrompt>,
        Res<KitPrompt>,
        Res<SwampEvent>,
    ),
    (damage, visits): (Res<CarDamage>, Res<Visits>),
    (mode, siege): (Res<GameMode>, Res<Siege>),
    ui: Res<UiStack>,
    navigation: Res<Navigation>,
    (deliveries, cars): (Res<Deliveries>, Query<&Transform, With<Car>>),
    (weather, terrain): (Res<Weather>, Res<Terrain>),
    strings: Res<CarbonStrings>,
    mut earnings: Local<Earnings>,
    mut view_model: ResMut<UtilityHudViewModel>,
) {
    earnings.update(scrap.0, time.delta_secs());
    let cards = UtilitySlot::ALL.map(|slot| {
        let utility = utilities.fitted(slot)?;
        let state = slots.0[slot.index()];
        let key = match (utility.activation(), slot) {
            (Activation::Passive, _) => "hud.utility.passive",
            (_, UtilitySlot::Front) => "hud.utility.front",
            (_, UtilitySlot::Back) => "hud.utility.back",
        };
        let needed = match utility.activation() {
            Activation::Press { uses, .. } => 1.0 / f32::from(uses) - 1e-3,
            Activation::Timed { .. } => 1.0,
            _ => 0.0,
        };
        Some(Card {
            name: utility_name(&strings, utility),
            key: strings.plain(key, &[]),
            charge: (state.charge * 100.0) as u8,
            on: state.on && utility.activation() != Activation::Passive,
            ready: state.charge >= needed,
        })
    });
    let scrap = if !mode.has_trade() {
        String::new()
    } else if earnings.left > 0.0 {
        strings.plain(
            "hud.scrap_gained",
            &[("scrap", number(scrap.0)), ("gain", number(earnings.gain))],
        )
    } else {
        strings.plain("hud.scrap", &[("scrap", number(scrap.0))])
    };
    // A window covers the prompt and takes its key.
    let open = ui.is_empty();
    let prompt = nearby.0.as_ref().filter(|_| open).map(|place| {
        let key = match place.kind {
            _ if place.shut => "hud.prompt.sacked",
            _ if place.dry(&visits, weather.today()) => "hud.prompt.gas_dry",
            _ if place.repairs() && damage.current < damage.max => "hud.prompt.gas",
            _ if place.repairs() => "hud.prompt.gas_full",
            _ if place.trade == Some(Trade::Gunsmith) => "hud.prompt.gunsmith",
            _ if place.trade == Some(Trade::Outfitter) => "hud.prompt.outfitter",
            SiteKind::Farm => "hud.prompt.farm",
            SiteKind::Warehouse => "hud.prompt.warehouse",
            SiteKind::Town => "hud.prompt.town",
            SiteKind::GasStation => "hud.prompt.gas",
            SiteKind::Station => "hud.prompt.station",
        };
        strings.plain(key, &[])
    });
    let prompt = prompt.or_else(|| {
        let key = match *reefs {
            _ if !open => return None,
            ReefPrompt::None => return None,
            ReefPrompt::PutOut => "hud.prompt.lighthouse_off",
            ReefPrompt::Light => "hud.prompt.lighthouse_on",
            ReefPrompt::Man => "hud.prompt.harpoon",
            ReefPrompt::Manned => "hud.prompt.harpoon_manned",
        };
        Some(strings.plain(key, &[]))
    });
    let prompt = prompt.or_else(|| {
        let key = match *mast {
            _ if !open => return None,
            MastPrompt::None => return None,
            MastPrompt::Take => "hud.prompt.mast",
            MastPrompt::Bare => "hud.prompt.mast_bare",
        };
        Some(strings.plain(key, &[]))
    });
    // The beaten train may stand at a place with a prompt of its own.
    let prompt = if open && kit.0 {
        Some(strings.plain("hud.prompt.repair_kit", &[]))
    } else {
        prompt
    };
    let prompt = match ghost.prompt() {
        _ if !open => prompt,
        BodyPrompt::None => prompt,
        BodyPrompt::Loot => Some(strings.plain("hud.prompt.wreck", &[])),
        BodyPrompt::Rob => Some(strings.plain("hud.prompt.wreck_watched", &[])),
    };
    let guide = navigation.target.map(|goal| {
        let place = strings.text(match goal {
            Goal::Delivery => "hud.guide.delivery",
            Goal::Grudge => "hud.guide.grudge",
            Goal::Nearest(kind) => match kind {
                SiteKind::Station => "hud.guide.station",
                SiteKind::Warehouse | SiteKind::Town => "hud.guide.guns",
                SiteKind::Farm => "hud.guide.farm",
                SiteKind::GasStation => "hud.guide.gas",
            },
        });
        let line = match navigation.state {
            GuideState::Searching => "hud.guide.searching",
            GuideState::Guiding => "hud.guide.guiding",
            GuideState::Behind => "hud.guide.behind",
            GuideState::NoWay => "hud.guide.no_way",
        };
        strings.plain(line, &[("place", CarbonInline::text(place))])
    });
    let cargo = deliveries.haul.as_ref().zip(cars.single().ok());
    let cargo = cargo.map(|(haul, car)| {
        let text = |key: &str| CarbonInline::text(strings.text(key));
        let left = haul.left(car.translation) / 1000.0;
        let whole = (haul.whole * 100.0).round() as u32;
        let arguments = [
            (
                "cargo",
                text(&format!("cargo.{}.name", haul.job.cargo.key())),
            ),
            ("place", text(destination_label(haul.job.kind))),
            ("whole", number(whole)),
            ("distance", number(format!("{left:.1}"))),
        ];
        strings.plain("hud.cargo", &arguments)
    });
    let siege = siege.front().map(|front| {
        let hold = ("hold", number((front.hold * 100.0).ceil() as u32));
        if front.wave == 0 {
            return strings.plain("hud.siege.coming", &[]);
        }
        if front.left == 0 {
            return strings.plain("hud.siege.rest", &[hold]);
        }
        let arguments = [
            hold,
            ("wave", number(front.wave)),
            ("waves", number(front.waves)),
            ("left", number(front.left)),
        ];
        strings.plain("hud.siege.wave", &arguments)
    });
    let weather = weather.known_change(terrain.seed).map(|next| {
        let time = duration(&strings, next.start - weather.clock.now);
        let arguments = [
            (
                "weather",
                CarbonInline::text(weather_name(&strings, next.kind)),
            ),
            ("time", CarbonInline::text(time)),
        ];
        strings.plain("hud.weather", &arguments)
    });
    view_model.set_if_neq(UtilityHudViewModel {
        cards,
        scrap,
        prompt,
        sight: open
            && !mode.has_weapons()
            && (*reefs == ReefPrompt::Manned || utilities.has_fitted(Utility::Winch)),
        guide,
        cargo,
        siege,
        weather,
    });
}

#[allow(clippy::type_complexity)]
pub(crate) fn utility_hud_projection(
    view_model: Res<UtilityHudViewModel>,
    theme: Res<CarbonTheme>,
    added: Query<(), Added<UtilityPart>>,
    mut texts: Query<(&UtilityPart, &mut Text)>,
    mut boxes: Query<(&UtilityPart, &mut Node, Option<&mut BackgroundColor>), Without<Text>>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let card = |slot: usize| view_model.cards[slot].as_ref();
    for (part, mut text) in &mut texts {
        let next = match *part {
            UtilityPart::Name(slot) => card(slot).map_or("", |card| &card.name),
            UtilityPart::Key(slot) => card(slot).map_or("", |card| &card.key),
            UtilityPart::Scrap => &view_model.scrap,
            UtilityPart::Prompt => view_model.prompt.as_deref().unwrap_or(""),
            UtilityPart::Guide => view_model.guide.as_deref().unwrap_or(""),
            UtilityPart::Cargo => view_model.cargo.as_deref().unwrap_or(""),
            UtilityPart::Siege => view_model.siege.as_deref().unwrap_or(""),
            UtilityPart::Weather => view_model.weather.as_deref().unwrap_or(""),
            _ => continue,
        };
        if text.0 != next {
            next.clone_into(&mut text.0);
        }
    }
    for (part, mut node, background) in &mut boxes {
        let shown = match *part {
            UtilityPart::Card(slot) => card(slot).is_some(),
            UtilityPart::PromptBox => view_model.prompt.is_some(),
            UtilityPart::Sight => view_model.sight,
            UtilityPart::GuideBox => view_model.guide.is_some(),
            UtilityPart::CargoBox => view_model.cargo.is_some(),
            UtilityPart::SiegeBox => view_model.siege.is_some(),
            UtilityPart::WeatherBox => view_model.weather.is_some(),
            UtilityPart::Charge(slot) => {
                let Some(card) = card(slot) else {
                    continue;
                };
                let width = percent(f32::from(card.charge));
                if node.width != width {
                    node.width = width;
                }
                let color = if card.on {
                    theme.accent
                } else if card.ready {
                    theme.positive
                } else {
                    theme.muted
                };
                if let Some(mut background) = background
                    && background.0 != color
                {
                    background.0 = color;
                }
                continue;
            }
            _ => continue,
        };
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}
