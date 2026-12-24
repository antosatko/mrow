//! Places of interest as stops: farms sell utilities, warehouses and
//! towns' markets sell gun upgrades and sometimes a gun, gas stations repair the
//! car for free once a day (`visits.rs`), and forecast stations tell the weather (`weather.rs`). A town
//! also has gunsmiths, outfitters (utilities) and garages (repairs) of its
//! own along its streets (`terrain/towns/trades.rs`).
//! Each place's stock comes from the world's seed; `SoldWares` remembers
//! what is gone and is saved with the game. Wares cost `Scrap`, which
//! wrecked enemies pay. A town saved from a siege sells for less, one that fell
//! is shut for the day. Zen drives have no shops.

use std::collections::BTreeSet;

use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{
    GameMode, GameplaySet,
    audio::{Sfx, SoundCue},
    car::{Car, CarDamage},
    controls::{ActionInput, InputAction},
    mode::with_trade,
    notifications::GameNotice,
    terrain::{Site, SiteKind, SiteMap, SummitMap, Terrain, Trade},
    ui_stack::UiStack,
    utilities::{Utilities, Utility, UtilitySlot},
    visits::Visits,
    weapons::{Armory, Loadout, TurretKind, Upgrade},
    weather::Weather,
};

/// How far outside a place's pad the car still counts as there, in metres.
const MARGIN: f32 = 6.0;
/// Utilities a farm stocks, and upgrades a warehouse or town does.
const FARM_STOCK: usize = 3;
const TOWN_UPGRADES: u32 = 4;
/// Chance that one of those also has a gun.
const GUN_CHANCE: f32 = 0.5;
/// Share of its first price everything gets dearer by with each purchase.
const INFLATION: f32 = 0.05;
/// Share of the price a town asks of who saved it.
const GRATEFUL: f32 = 0.75;
/// The most wares one place has.
pub const MAX_WARES: usize = 5;
/// Numbers `SoldWares` sets aside for each shop of a region; saved games
/// hold them.
const SHELF: u8 = 16;
/// Upgrades a town's gunsmith has beside a gun, and utilities an outfitter.
const GUNSMITH_UPGRADES: u32 = 4;

/// The player's money, from wrecked enemies.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scrap(pub u32);

/// Something for sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ware {
    Utility(Utility),
    Upgrade(Upgrade),
    /// Goes onto the car; the gun there is kept.
    Gun(TurretKind),
}

impl Ware {
    /// What it costs after the purchases in `sold`, at most places.
    fn price(self, sold: &SoldWares) -> u32 {
        let first = match self {
            Self::Utility(Utility::LuckyCat | Utility::Battery | Utility::Gyro) => 60,
            Self::Utility(Utility::Shield | Utility::PointDefense | Utility::RocketBurst) => 100,
            Self::Utility(_) => 80,
            Self::Upgrade(upgrade) => match upgrade.rarity_weight() {
                3.. => 25,
                2 => 40,
                _ => 50,
            },
            Self::Gun(_) => 120,
        };
        (first as f32 * (1.0 + INFLATION * sold.0.len() as f32)).round() as u32
    }

    /// Whether buying it would change nothing.
    pub fn owned(self, utilities: &Utilities, loadout: &Loadout) -> bool {
        match self {
            Self::Utility(utility) => utilities.owns(utility),
            Self::Upgrade(_) => false,
            Self::Gun(kind) => loadout.owns(kind),
        }
    }
}

/// Wares already bought: the place's region and the ware's position in its
/// stock.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct SoldWares(pub BTreeSet<(i32, i32, u8)>);

/// The place the car is in.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub kind: SiteKind,
    /// In one of a town's own shops, what it deals in.
    pub trade: Option<Trade>,
    pub(crate) region: IVec2,
    /// Which of the region's shops it is: a place's own first, then a
    /// town's others.
    pub(crate) shop: u8,
    /// Raiders sacked the town today, and nothing is open.
    pub shut: bool,
    /// What it sells. Positions stay the same as things are sold.
    pub stock: Vec<Ware>,
}

impl Place {
    /// Whether the car is mended here, for free.
    pub fn repairs(&self) -> bool {
        !self.shut && (self.kind == SiteKind::GasStation || self.trade == Some(Trade::Garage))
    }

    /// Whether the player saved this town.
    pub fn grateful(&self, visits: &Visits) -> bool {
        self.kind == SiteKind::Town && visits.rescued(self.region)
    }

    /// What it asks for a ware.
    pub fn price(&self, ware: Ware, sold: &SoldWares, visits: &Visits) -> u32 {
        let price = ware.price(sold);
        if self.grateful(visits) {
            (price as f32 * GRATEFUL).round() as u32
        } else {
            price
        }
    }

    /// Whether it has mended the car today and can do no more.
    pub fn dry(&self, visits: &Visits, today: u32) -> bool {
        self.repairs() && visits.dry(self.region, self.shop, today)
    }

    pub fn sold(&self, sold: &SoldWares, ware: usize) -> bool {
        sold.0.contains(&self.key(ware))
    }

    /// What `SoldWares` calls a ware. Each shop has `SHELF` numbers.
    fn key(&self, ware: usize) -> (i32, i32, u8) {
        let index = self.shop * SHELF + ware as u8;
        (self.region.x, self.region.y, index)
    }
}

/// The place the car is in right now, if any.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct NearbyPlace(pub Option<Place>);

/// Positions in the place's stock the shop window asks to buy.
#[derive(Resource, Debug, Default)]
pub struct BuyRequests(pub Vec<usize>);

pub struct ShopsPlugin;

impl Plugin for ShopsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Scrap>()
            .init_resource::<SoldWares>()
            .init_resource::<Visits>()
            .init_resource::<NearbyPlace>()
            .init_resource::<BuyRequests>()
            .add_systems(
                OnEnter(AppState::InGame),
                |mut nearby: ResMut<NearbyPlace>, mut requests: ResMut<BuyRequests>| {
                    nearby.0 = None;
                    requests.0.clear();
                },
            )
            .add_systems(
                Update,
                (
                    repair.in_set(GameplaySet::Input).run_if(with_trade),
                    (find_place, buy_wares.run_if(with_trade))
                        .chain()
                        .in_set(GameplaySet::Simulation),
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// A well-mixed hash of the seed, a place's region, and a salt.
fn hash(seed: u32, region: IVec2, salt: u32) -> u32 {
    let mut x = seed ^ 0x3C6E_F372 ^ salt.wrapping_mul(0x9E37_79B9);
    x ^= (region.x as u32).wrapping_mul(0x85EB_CA6B);
    x = x.rotate_left(13) ^ (region.y as u32).wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^ (x >> 16)
}

/// What the place in `region` sells.
fn stock(seed: u32, region: IVec2, kind: SiteKind) -> Vec<Ware> {
    match kind {
        SiteKind::GasStation | SiteKind::Station => Vec::new(),
        SiteKind::Farm => utilities(seed, region, 0),
        SiteKind::Warehouse | SiteKind::Town => {
            let mut wares: Vec<Ware> = (0..TOWN_UPGRADES)
                .map(|salt| Ware::Upgrade(Upgrade::drawn(hash(seed, region, salt))))
                .collect();
            if (hash(seed, region, 90) % 1000) as f32 / 1000.0 < GUN_CHANCE {
                let pick = hash(seed, region, 91) as usize % TurretKind::ALL.len();
                wares.push(Ware::Gun(TurretKind::ALL[pick]));
            }
            wares
        }
    }
}

/// Different utilities, always one for either slot.
fn utilities(seed: u32, region: IVec2, first_salt: u32) -> Vec<Ware> {
    let mut left: Vec<Utility> = Utility::sold().collect();
    let mut draw = |salt: u32, slot: Option<UtilitySlot>| {
        let fitting: Vec<Utility> = left
            .iter()
            .copied()
            .filter(|utility| slot.is_none_or(|slot| utility.slot() == slot))
            .collect();
        let pick = fitting[hash(seed, region, salt) as usize % fitting.len()];
        left.retain(|utility| *utility != pick);
        Ware::Utility(pick)
    };
    [Some(UtilitySlot::Front), Some(UtilitySlot::Back), None]
        .into_iter()
        .zip(first_salt..)
        .map(|(slot, salt)| draw(salt, slot))
        .take(FARM_STOCK)
        .collect()
}

/// What shop number `shop` of the town in `region` sells.
fn trade_stock(seed: u32, region: IVec2, shop: u8, trade: Trade) -> Vec<Ware> {
    let salt = 100 * shop as u32;
    match trade {
        Trade::Garage => Vec::new(),
        Trade::Outfitter => utilities(seed, region, salt),
        Trade::Gunsmith => {
            let gun = hash(seed, region, salt + 91) as usize % TurretKind::ALL.len();
            (0..GUNSMITH_UPGRADES)
                .map(|i| Ware::Upgrade(Upgrade::drawn(hash(seed, region, salt + i))))
                .chain([Ware::Gun(TurretKind::ALL[gun])])
                .collect()
        }
    }
}

/// Whether `at` is in `site`, as far as shops and the guide care.
pub(crate) fn inside(site: &Site, at: Vec2) -> bool {
    at.distance(site.shop) < site.shop_radius() + MARGIN
}

/// Whether a place that sells things has nothing left the player can use.
pub(crate) fn sold_out(
    seed: u32,
    region: IVec2,
    kind: SiteKind,
    sold: &SoldWares,
    utilities: &Utilities,
    loadout: &Loadout,
) -> bool {
    let stock = stock(seed, region, kind);
    !stock.is_empty()
        && stock.iter().zip(0..).all(|(ware, index)| {
            ware.owned(utilities, loadout) || sold.0.contains(&(region.x, region.y, index))
        })
}

fn find_place(
    terrain: Res<Terrain>,
    mode: Res<GameMode>,
    (visits, weather): (Res<Visits>, Res<Weather>),
    cars: Query<&Transform, With<Car>>,
    mut nearby: ResMut<NearbyPlace>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let at = car.translation.xz();
    if mode.is_race() {
        nearby.set_if_neq(NearbyPlace(None));
        return;
    }
    // A town's shops, each at its bay, before the market.
    let serving = (terrain.height.town_near(at))
        .filter(|_| mode.has_trade())
        .and_then(|town| Some((town.center(), town.serving(at)?)));
    if let Some((center, (index, trade))) = serving {
        let region = SiteMap::region_of(center);
        let shop = index as u8 + 1;
        let shut = visits.sacked(region, weather.today());
        let same =
            |place: &Place| place.region == region && place.shop == shop && place.shut == shut;
        if !nearby.0.as_ref().is_some_and(same) {
            nearby.0 = Some(Place {
                kind: SiteKind::Town,
                trade: Some(trade),
                region,
                shop,
                shut,
                stock: if shut {
                    Vec::new()
                } else {
                    trade_stock(terrain.seed, region, shop, trade)
                },
            });
        }
        return;
    }
    // Without trade there is only the weather to ask about.
    let site = terrain
        .height
        .site_near(at)
        .filter(|_| mode.has_trade())
        .into_iter()
        .chain(terrain.height.station_in_cell(SummitMap::cell_of(at)))
        .find(|site| inside(site, at));
    let Some(site) = site else {
        nearby.set_if_neq(NearbyPlace(None));
        return;
    };
    let region = SiteMap::region_of(site.center);
    let kind = site.kind;
    let shut = kind == SiteKind::Town && visits.sacked(region, weather.today());
    let same = |place: &Place| {
        place.region == region && place.kind == kind && place.shop == 0 && place.shut == shut
    };
    if !nearby.0.as_ref().is_some_and(same) {
        nearby.0 = Some(Place {
            kind,
            trade: None,
            region,
            shop: 0,
            shut,
            stock: if shut {
                Vec::new()
            } else {
                stock(terrain.seed, region, kind)
            },
        });
    }
}

fn repair(
    input: ActionInput,
    ui: Res<UiStack>,
    nearby: Res<NearbyPlace>,
    weather: Res<Weather>,
    mut visits: ResMut<Visits>,
    mut damage: ResMut<CarDamage>,
    mut notices: MessageWriter<GameNotice>,
) {
    let today = weather.today();
    let Some(place) = (nearby.0.as_ref()).filter(|place| place.repairs()) else {
        return;
    };
    if place.dry(&visits, today)
        || !ui.is_empty()
        || !input.just_pressed(InputAction::Interact)
        || damage.wrecked()
        || damage.current >= damage.max
    {
        return;
    }
    damage.current = damage.max;
    visits.mend(place.region, place.shop, today);
    notices.write(GameNotice::Repaired);
}

/// Carries out the shop window's requests, while the window pauses the
/// drive.
#[allow(clippy::too_many_arguments)]
fn buy_wares(
    mut commands: Commands,
    nearby: Res<NearbyPlace>,
    mut requests: ResMut<BuyRequests>,
    mut sold: ResMut<SoldWares>,
    mut scrap: ResMut<Scrap>,
    mut armory: ResMut<Armory>,
    mut loadout: ResMut<Loadout>,
    mut utilities: ResMut<Utilities>,
    visits: Res<Visits>,
) {
    if requests.0.is_empty() {
        return;
    }
    let requests = std::mem::take(&mut requests.0);
    let Some(place) = &nearby.0 else {
        return;
    };
    for index in requests {
        let Some(ware) = place.stock.get(index).copied() else {
            continue;
        };
        if ware.owned(&utilities, &loadout)
            || place.sold(&sold, index)
            || scrap.0 < place.price(ware, &sold, &visits)
        {
            continue;
        }
        scrap.0 -= place.price(ware, &sold, &visits);
        sold.0.insert(place.key(index));
        match ware {
            Ware::Utility(utility) => utilities.add(utility),
            Ware::Upgrade(upgrade) => armory.stash.push(upgrade),
            Ware::Gun(kind) => loadout.add(kind),
        }
        commands.write_message(SoundCue::flat(Sfx::Purchase));
    }
}
