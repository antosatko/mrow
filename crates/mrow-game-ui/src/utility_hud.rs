//! The HUD's utilities, scrap, the prompt at a place of interest, the cargo on
//! board, a siege, and the next weather a forecast told of: their ViewModel and
//! projection.

use bevy::prelude::*;
use mrow_ui::{CarbonStrings, show_node};

use crate::{
    forecast::duration,
    hud_look::{
        ACTIVE, HudIcon, INK, IconParts, MUTED, READY, hull_fill, low_fill, show_icon, underline,
    },
    strings::number,
};
use mrow_gameplay::{
    BodyPrompt, GameMode, Siege, SwampEvent,
    car::CarDamage,
    deliveries::{Cargo, Deliveries},
    railways::KitPrompt,
    reefs::ReefPrompt,
    shops::{NearbyPlace, Scrap},
    terrain::{SiteKind, Terrain, Trade},
    transmitter::MastPrompt,
    ui_stack::UiStack,
    utilities::{Activation, Utilities, Utility, UtilitySlot, UtilitySlots},
    visits::Visits,
    weather::{Weather, WeatherKind},
};

/// Seconds the last earnings show beside the scrap count.
const GAIN_TIME: f32 = 2.5;
/// Percent up to which cargo and a besieged market are in danger.
const LOW: u8 = 35;

/// A part of the utility HUD the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum UtilityPart {
    /// A slot, shown while something is fitted there.
    Slot(usize),
    Icon(usize),
    Key(usize),
    Charge(usize),
    /// Shown in modes with trade.
    ScrapBox,
    #[default]
    Scrap,
    /// What was just earned.
    Gain,
    PromptBox,
    Prompt,
    /// The sight of a manned harpoon gun or of the winch, where the mode has
    /// no crosshair.
    Sight,
    /// What the car carries, and how whole it is.
    CargoBox,
    CargoIcon,
    CargoFill,
    /// How the siege of the town goes.
    SiegeBox,
    Hold,
    Wave,
    LeftBox,
    Left,
    /// The next weather, once a station has told of it.
    WeatherBox,
    WeatherIcon,
    Weather,
}

#[derive(Clone, Debug, PartialEq)]
struct Slot {
    utility: Utility,
    /// Empty if it works by itself.
    key: String,
    /// Charge left, in whole percent, and the uses a full one holds.
    charge: u8,
    uses: u8,
    passive: bool,
    on: bool,
    /// A press would do something.
    ready: bool,
}

#[derive(Debug, PartialEq)]
struct SiegeView {
    /// What is left of the market, in whole percent.
    hold: u8,
    /// Empty before the first wave.
    wave: String,
    left: usize,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct UtilityHudViewModel {
    slots: [Option<Slot>; UtilitySlot::COUNT],
    /// None in modes without trade.
    scrap: Option<u32>,
    gain: u32,
    prompt: Option<String>,
    sight: bool,
    /// With how whole it is, in percent.
    cargo: Option<(Cargo, u8)>,
    siege: Option<SiegeView>,
    /// With the time until then.
    weather: Option<(WeatherKind, String)>,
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
    deliveries: Res<Deliveries>,
    (weather, terrain): (Res<Weather>, Res<Terrain>),
    strings: Res<CarbonStrings>,
    mut earnings: Local<Earnings>,
    mut view_model: ResMut<UtilityHudViewModel>,
) {
    earnings.update(scrap.0, time.delta_secs());
    let slots = UtilitySlot::ALL.map(|slot| {
        let utility = utilities.fitted(slot)?;
        let state = &slots.0[slot.index()];
        let passive = utility.activation() == Activation::Passive;
        let key = match slot {
            _ if passive => String::new(),
            UtilitySlot::Front => strings.plain("hud.utility.front", &[]),
            UtilitySlot::Side => strings.plain("hud.utility.side", &[]),
            UtilitySlot::Back => strings.plain("hud.utility.back", &[]),
        };
        let (uses, needed) = match utility.activation() {
            Activation::Press { uses, .. } => (uses.max(1), 1.0 / f32::from(uses) - 1e-3),
            Activation::Timed { .. } => (1, 1.0),
            _ => (1, 0.0),
        };
        Some(Slot {
            utility,
            key,
            charge: (state.charge * 100.0).round() as u8,
            uses,
            passive,
            on: state.on && !passive,
            ready: state.charge >= needed,
        })
    });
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
    let cargo =
        (deliveries.haul.as_ref()).map(|haul| (haul.job.cargo, (haul.whole * 100.0).round() as u8));
    let siege = siege.front().map(|front| SiegeView {
        hold: (front.hold * 100.0).ceil() as u8,
        wave: if front.wave == 0 {
            String::new()
        } else {
            let arguments = [("wave", number(front.wave)), ("waves", number(front.waves))];
            strings.plain("hud.wave", &arguments)
        },
        left: front.left,
    });
    let weather = weather.known_change(terrain.seed).map(|next| {
        (
            next.kind,
            duration(&strings, next.start - weather.clock.now),
        )
    });
    view_model.set_if_neq(UtilityHudViewModel {
        slots,
        scrap: mode.has_trade().then_some(scrap.0),
        gain: if earnings.left > 0.0 {
            earnings.gain
        } else {
            0
        },
        prompt,
        sight: open
            && !mode.has_weapons()
            && (*reefs == ReefPrompt::Manned || utilities.has_fitted(Utility::Winch)),
        cargo,
        siege,
        weather,
    });
}

#[allow(clippy::type_complexity)]
pub(crate) fn utility_hud_projection(
    view_model: Res<UtilityHudViewModel>,
    added: Query<(), Added<UtilityPart>>,
    mut parts: Query<(
        &UtilityPart,
        &mut Node,
        Option<&mut Text>,
        Option<IconParts>,
        Option<&mut BackgroundGradient>,
    )>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let slot = |slot: usize| view_model.slots[slot].as_ref();
    let siege = view_model.siege.as_ref();
    for (part, mut node, text, image, gradient) in &mut parts {
        let write = |next: &str| {
            if let Some(mut text) = text
                && text.0 != next
            {
                next.clone_into(&mut text.0);
            }
        };
        let show = |icon: HudIcon, color: Color| {
            if let Some(mut image) = image {
                show_icon(&mut image, icon, color);
            }
        };
        match *part {
            UtilityPart::Slot(index) => show_node(&mut node, slot(index).is_some()),
            UtilityPart::ScrapBox => show_node(&mut node, view_model.scrap.is_some()),
            UtilityPart::PromptBox => show_node(&mut node, view_model.prompt.is_some()),
            UtilityPart::Sight => show_node(&mut node, view_model.sight),
            UtilityPart::CargoBox => show_node(&mut node, view_model.cargo.is_some()),
            UtilityPart::SiegeBox => show_node(&mut node, siege.is_some()),
            UtilityPart::LeftBox => {
                show_node(&mut node, siege.is_some_and(|siege| siege.left > 0));
            }
            UtilityPart::WeatherBox => show_node(&mut node, view_model.weather.is_some()),
            UtilityPart::Key(index) => write(slot(index).map_or("", |slot| &slot.key)),
            UtilityPart::Scrap => write(&view_model.scrap.unwrap_or(0).to_string()),
            UtilityPart::Gain => {
                show_node(&mut node, view_model.gain > 0);
                write(&format!("+{}", view_model.gain));
            }
            UtilityPart::Prompt => write(view_model.prompt.as_deref().unwrap_or("")),
            UtilityPart::Wave => write(siege.map_or("", |siege| &siege.wave)),
            UtilityPart::Left => {
                write(&siege.map_or(0, |siege| siege.left).to_string());
            }
            UtilityPart::Weather => {
                write(view_model.weather.as_ref().map_or("", |(_, time)| time));
            }
            UtilityPart::Icon(index) => {
                if let Some(slot) = slot(index) {
                    let color = match slot {
                        Slot { on: true, .. } => ACTIVE,
                        Slot { ready: true, .. } => INK,
                        _ => MUTED.with_alpha(0.55),
                    };
                    show(HudIcon::Utility(slot.utility), color);
                }
            }
            UtilityPart::CargoIcon => {
                if let Some((cargo, _)) = view_model.cargo {
                    show(HudIcon::from(cargo), INK);
                }
            }
            UtilityPart::WeatherIcon => {
                if let Some((kind, _)) = view_model.weather {
                    show(HudIcon::from(kind), INK);
                }
            }
            UtilityPart::Charge(index) => {
                let (Some(slot), Some(mut gradient)) = (slot(index), gradient) else {
                    continue;
                };
                // One that works by itself has none, but keeps the space.
                let next = if slot.passive {
                    BackgroundGradient::default()
                } else {
                    let color = if slot.on { ACTIVE } else { READY };
                    underline(f32::from(slot.charge) / 100.0, slot.uses, color)
                };
                gradient.set_if_neq(next);
            }
            UtilityPart::CargoFill | UtilityPart::Hold => {
                let share = match part {
                    UtilityPart::Hold => siege.map(|siege| siege.hold),
                    _ => view_model.cargo.map(|(_, whole)| whole),
                };
                let (Some(share), Some(mut gradient)) = (share, gradient) else {
                    continue;
                };
                let width = percent(f32::from(share));
                if node.width != width {
                    node.width = width;
                }
                gradient.set_if_neq(if share <= LOW {
                    low_fill()
                } else {
                    hull_fill()
                });
            }
        }
    }
}
