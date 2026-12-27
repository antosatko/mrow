//! The shop window's ViewModel, buy buttons and projection: what the farm
//! or town the car is in sells, and the delivery job it has. Buying asks
//! gameplay through `BuyRequests`, the job's button through `JobRequest`.
//! The scene lives in `screens/shop.rs`.

use bevy::{prelude::*, ui::InteractionDisabled, ui_widgets::Activate};
use mrow_ui::{
    CarbonInline, CarbonReferenceIndex, CarbonReveal, CarbonRichText, CarbonStatus, CarbonStrings,
    set_display,
};

use crate::{
    garage::turret_label,
    glossary::slot_label,
    gun_building::{fits_line, upgrade_name, utility_name},
    strings::number,
};
use mrow_gameplay::{
    deliveries::{Deliveries, Job, JobBoard, JobRequest},
    shops::{BuyRequests, NearbyPlace, Scrap, SoldWares, Ware},
    terrain::{SiteKind, Trade},
    utilities::{Activation, Utilities, Utility, UtilitySlot},
    visits::Visits,
    weapons::{Armory, Loadout},
};

#[derive(Clone, Debug, PartialEq)]
struct ShopRow {
    name: String,
    /// What kind of thing it is and where it goes.
    kind: CarbonRichText,
    description: CarbonRichText,
    button: String,
    can_buy: bool,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct ShopViewModel {
    place: CarbonRichText,
    scrap: CarbonRichText,
    rows: Vec<ShopRow>,
    /// The delivery job on offer or being done.
    job: Option<ShopRow>,
    /// What the job's button asks for.
    job_request: JobRequest,
}

/// The number of the job's row, which the wares' rows come after.
pub(crate) const JOB_ROW: usize = usize::MAX;

impl ShopViewModel {
    fn row(&self, index: usize) -> Option<&ShopRow> {
        if index == JOB_ROW {
            self.job.as_ref()
        } else {
            self.rows.get(index)
        }
    }
}

/// Text the projection writes.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShopText {
    Name(usize),
    Button(usize),
}

/// Rich text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ShopLine {
    #[default]
    Scrap,
    Place,
    Kind(usize),
    Description(usize),
}

/// A row, hidden past the end of the stock.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct ShopRowNode(pub usize);

#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct BuyButton(pub usize);

/// Where a utility goes and how it is worked, as in "Back · hold G".
pub(crate) fn utility_kind(strings: &CarbonStrings, utility: Utility) -> Vec<CarbonInline> {
    let slot = slot_label(utility.slot());
    let (hold, press) = match utility.slot() {
        UtilitySlot::Front => ("utility_kind.hold_front", "utility_kind.press_front"),
        UtilitySlot::Side => ("utility_kind.hold_side", "utility_kind.press_side"),
        UtilitySlot::Back => ("utility_kind.hold_back", "utility_kind.press_back"),
    };
    let how = match utility.activation() {
        Activation::Passive => "utility_kind.passive",
        Activation::Hold | Activation::Burn { .. } => hold,
        Activation::Toggle | Activation::Press { .. } | Activation::Timed { .. } => press,
    };
    let how = strings.rich(
        how,
        &CarbonReferenceIndex::default(),
        &CarbonReveal::default(),
        &[],
    );
    let mut line = vec![CarbonInline::text(format!("{} · ", strings.text(slot)))];
    line.extend(how.0);
    line
}

/// Where a job leads, by kind of place.
pub(crate) const fn destination_label(kind: SiteKind) -> &'static str {
    match kind {
        SiteKind::Farm => "cargo.to_farm",
        SiteKind::Town => "cargo.to_town",
        _ => "cargo.to_warehouse",
    }
}

/// The row of the delivery job, and what its button does.
fn job_row(
    strings: &CarbonStrings,
    deliveries: &Deliveries,
    board: &JobBoard,
    rich: impl Fn(&str, &[(&str, CarbonInline)]) -> CarbonRichText,
) -> (Option<ShopRow>, JobRequest) {
    let row = |job: &Job, button: String| ShopRow {
        name: strings.text(&format!("cargo.{}.name", job.cargo.key())),
        kind: rich(
            "cargo.way",
            &[
                (
                    "place",
                    CarbonInline::text(strings.text(destination_label(job.kind))),
                ),
                ("distance", number(format!("{:.1}", job.road / 1000.0))),
            ],
        ),
        description: rich(&format!("cargo.{}.description", job.cargo.key()), &[]),
        button,
        can_buy: true,
    };
    if let Some(haul) = &deliveries.haul {
        let row = row(&haul.job, strings.text("cargo.drop"));
        return (Some(row), JobRequest::Drop);
    }
    if let Some(job) = board.offer() {
        let button = strings.plain("cargo.take", &[("pay", number(job.pay))]);
        return (Some(row(job, button)), JobRequest::Take);
    }
    let row = board.asking().then(|| ShopRow {
        name: strings.text("cargo.title"),
        kind: rich("cargo.asking", &[]),
        description: CarbonRichText::default(),
        button: strings.text("cargo.wait"),
        can_buy: false,
    });
    (row, JobRequest::None)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_shop_view_model(
    nearby: Res<NearbyPlace>,
    sold: Res<SoldWares>,
    scrap: Res<Scrap>,
    utilities: Res<Utilities>,
    loadout: Res<Loadout>,
    armory: Res<Armory>,
    (deliveries, board, visits): (Res<Deliveries>, Res<JobBoard>, Res<Visits>),
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
    mut view_model: ResMut<ShopViewModel>,
) {
    if !nearby.is_changed()
        && !sold.is_changed()
        && !scrap.is_changed()
        && !utilities.is_changed()
        && !loadout.is_changed()
        && !armory.is_changed()
        && !deliveries.is_changed()
        && !board.is_changed()
        && !strings.is_changed()
    {
        return;
    }
    let Some(place) = &nearby.0 else {
        return;
    };
    let gun = loadout.gun.kind;
    let rich = |key: &str, args: &[(&str, CarbonInline)]| strings.rich(key, &index, &reveal, args);
    let describe = |ware: Ware| match ware {
        Ware::Utility(utility) => (
            utility_name(&strings, utility),
            CarbonRichText(utility_kind(&strings, utility)),
            rich(&format!("utility.{}.description", utility.key()), &[]),
        ),
        Ware::Upgrade(upgrade) => {
            let mut kind = fits_line(&strings, upgrade);
            let held = armory.count(upgrade);
            if upgrade.only().is_some_and(|only| only != gun) {
                let note = strings.text("shop.wrong_gun");
                kind.push(CarbonInline::Status(note, CarbonStatus::Danger));
            } else if held > 0 {
                let note = strings.plain("shop.in_stash", &[("count", number(held))]);
                kind.push(CarbonInline::Status(note, CarbonStatus::Positive));
            }
            (
                upgrade_name(&strings, upgrade),
                CarbonRichText(kind),
                rich(&format!("upgrade.{}.description", upgrade.key()), &[]),
            )
        }
        Ware::Gun(kind) => {
            let fitted = CarbonInline::text(strings.text(turret_label(gun)));
            (
                strings.text(turret_label(kind)),
                rich("shop.gun", &[("gun", fitted)]),
                rich(&format!("garage.turret_description.{}", kind.key()), &[]),
            )
        }
    };
    let offer = |index: usize, ware: Ware| {
        let price = place.price(ware, &sold, &visits);
        if place.sold(&sold, index) {
            (strings.text("shop.sold"), false)
        } else if ware.owned(&utilities, &loadout) {
            (strings.text("shop.owned"), false)
        } else if scrap.0 < price {
            let arguments = [
                ("price", number(price)),
                ("missing", number(price - scrap.0)),
            ];
            (strings.plain("shop.short", &arguments), false)
        } else {
            let arguments = [("price", number(price))];
            (strings.plain("shop.buy", &arguments), true)
        }
    };
    let rows = place
        .stock
        .iter()
        .enumerate()
        .map(|(index, &ware)| {
            let (name, kind, description) = describe(ware);
            let (button, can_buy) = offer(index, ware);
            ShopRow {
                name,
                kind,
                description,
                button,
                can_buy,
            }
        })
        .collect();
    let (job, job_request) = job_row(&strings, &deliveries, &board, rich);
    let title = match (place.trade, place.kind) {
        (Some(Trade::Outfitter), _) => "shop.outfitter",
        (Some(_), _) => "shop.gunsmith",
        (_, SiteKind::Farm) => "shop.farm",
        (_, SiteKind::Town) => "shop.town",
        _ => "shop.warehouse",
    };
    let mut title = rich(title, &[]);
    if place.grateful(&visits) {
        title.0.push(CarbonInline::text(" "));
        title.0.extend(rich("shop.grateful", &[]).0);
    }
    view_model.set_if_neq(ShopViewModel {
        place: title,
        scrap: rich("shop.scrap", &[("scrap", number(scrap.0))]),
        rows,
        job,
        job_request,
    });
}

pub(crate) fn buy_ware(
    activate: On<Activate>,
    buttons: Query<&BuyButton>,
    view_model: Res<ShopViewModel>,
    mut requests: ResMut<BuyRequests>,
    mut job: ResMut<JobRequest>,
) {
    if let Ok(button) = buttons.get(activate.entity)
        && view_model.row(button.0).is_some_and(|row| row.can_buy)
    {
        if button.0 == JOB_ROW {
            *job = view_model.job_request;
        } else {
            requests.0.push(button.0);
        }
    }
}

pub(crate) fn shop_projection(
    mut commands: Commands,
    view_model: Res<ShopViewModel>,
    added: Query<(), Added<ShopText>>,
    mut texts: Query<(&ShopText, &mut Text)>,
    mut lines: Query<(&ShopLine, &mut CarbonRichText)>,
    mut rows: Query<(&ShopRowNode, &mut Node, &mut Visibility)>,
    buttons: Query<(Entity, &BuyButton, Has<InteractionDisabled>)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let vm = &*view_model;
    let row = |index: usize, field: fn(&ShopRow) -> &String| vm.row(index).map(field);
    for (part, mut text) in &mut texts {
        let next = match *part {
            ShopText::Name(index) => row(index, |row| &row.name),
            ShopText::Button(index) => row(index, |row| &row.button),
        };
        if let Some(next) = next
            && text.0 != *next
        {
            text.0.clone_from(next);
        }
    }
    for (line, mut content) in &mut lines {
        let next = match *line {
            ShopLine::Scrap => Some(&vm.scrap),
            ShopLine::Place => Some(&vm.place),
            ShopLine::Kind(index) => vm.row(index).map(|row| &row.kind),
            ShopLine::Description(index) => vm.row(index).map(|row| &row.description),
        };
        if let Some(next) = next
            && *content != *next
        {
            content.clone_from(next);
        }
    }
    for (row, mut node, mut visibility) in &mut rows {
        let (display, shown) = if vm.row(row.0).is_some() {
            (Display::Flex, Visibility::Inherited)
        } else {
            (Display::None, Visibility::Hidden)
        };
        set_display(&mut node, display);
        visibility.set_if_neq(shown);
    }
    for (entity, button, disabled) in &buttons {
        let can_buy = vm.row(button.0).is_some_and(|row| row.can_buy);
        if can_buy && disabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        } else if !can_buy && !disabled {
            commands.entity(entity).insert(InteractionDisabled);
        }
    }
}
