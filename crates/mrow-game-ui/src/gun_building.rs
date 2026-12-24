//! The vehicle designer (the gun and utilities window): what is selected,
//! held and pointed at, and the ViewModel derived from it and the car.
//! `gun_building/tree.rs` lays the car's places out as a tree,
//! `gun_building/input.rs` turns clicks and drops into requests, and
//! `gun_building/projection.rs` draws the result. The scene lives in
//! `screens/gun_building.rs`.

mod input;
mod projection;
mod tree;

pub(crate) use input::{activate_build_button, drop_part, track_hovered_part};
pub(crate) use projection::gun_building_projection;
pub(crate) use tree::{CAR, CARD, NODES};

use bevy::prelude::*;
use mrow_ui::{CarbonInline, CarbonItemDrag, CarbonStrings};

use crate::glossary::socket_term;
use mrow_gameplay::{
    GameMode,
    utilities::{Utilities, Utility, UtilitySlot},
    vehicle::WeaponTuning,
    weapons::{Armory, Loadout, Socket, TurretKind, Upgrade},
};
use tree::{Part, Place, TreeNode, takes, with_fitted, with_moved};

/// Cards authored in the tray: every upgrade, every utility and every gun.
pub(crate) const TRAY: usize = Upgrade::ALL.len() + Utility::ALL.len() + TurretKind::ALL.len();

/// UI state only: the build itself lives in `Loadout` and `Utilities`.
#[derive(Resource, Debug, Default)]
pub(crate) struct GunBuildingSelection {
    /// The node whose parts the tray lists.
    selected: Option<Place>,
    /// A part picked up in the tray, waiting for a place.
    held: Option<Part>,
    /// The button under the pointer.
    hovered: Option<BuildButton>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TrayCard {
    part: Part,
    count: usize,
    /// The car can take it, and does not have it fitted already.
    usable: bool,
}

/// What the details describe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Subject {
    /// Nothing: how the window works.
    #[default]
    Hint,
    Part(Part),
    Gun,
    Socket(Socket),
    Slot(UtilitySlot),
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct GunBuildingViewModel {
    /// The gun, in modes with one.
    gun: Option<TurretKind>,
    nodes: Vec<TreeNode>,
    selected: Option<usize>,
    hovered: Option<BuildButton>,
    /// The part being dragged or held.
    carried: Option<Part>,
    /// The node a part is being dragged off.
    lifted: Option<usize>,
    tray: Vec<TrayCard>,
    subject: Subject,
    /// The selected node holds something that can be taken out.
    removable: bool,
    /// Reactor energy a shot costs, and would cost with the part under
    /// consideration, rounded up; the reactor's size, rounded down.
    energy: u32,
    energy_after: Option<u32>,
    budget: u32,
}

/// Buttons the window's observers answer.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuildButton {
    Node(usize),
    /// A card in the tray, by position.
    Tray(usize),
    /// Takes the selected node's upgrade out.
    Remove,
    /// Lists every part again.
    ShowAll,
}

impl Default for BuildButton {
    fn default() -> Self {
        Self::Node(0)
    }
}

/// Boxes the projection places, colours, shows or hides.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildPart {
    #[default]
    Canvas,
    Car,
    /// A node's frame, which parts are dropped on, and its face.
    Card(usize),
    Face(usize),
    /// The coloured edge of a node.
    Edge(usize),
    /// The two halves of the line to a node.
    Stub(usize),
    Elbow(usize),
    /// The tray, which takes parts dragged off the tree.
    Tray,
    TrayCard(usize),
    TrayFace(usize),
    /// One of a tray card's edge colours, a socket it fits each.
    TrayEdge(usize, usize),
    /// Nothing in the stash for what is selected.
    TrayEmpty,
    ShowAll,
    Remove,
    EnergyFill,
    /// The energy the part under consideration would add.
    EnergyGhost,
}

/// Plain text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildText {
    #[default]
    Title,
    TrayTitle,
    NodeTag(usize),
    NodeName(usize),
    TrayTag(usize),
    TrayName(usize),
    TrayCount(usize),
}

/// Rich text the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BuildLine {
    #[default]
    Energy,
    /// What kind of thing it is and where it goes.
    Kind,
    Body,
    /// What fitting it would do to the energy per shot.
    Change,
}

pub(crate) fn reset_gun_building(mut selection: ResMut<GunBuildingSelection>) {
    *selection = default();
}

pub(crate) fn upgrade_name(strings: &CarbonStrings, upgrade: Upgrade) -> String {
    strings.text(&format!("upgrade.{}.name", upgrade.key()))
}

pub(crate) fn utility_name(strings: &CarbonStrings, utility: Utility) -> String {
    strings.text(crate::garage::utility_label(utility))
}

/// The sockets an upgrade fits, and the gun if it is for one alone.
pub(crate) fn fits_line(strings: &CarbonStrings, upgrade: Upgrade) -> Vec<CarbonInline> {
    let mut line = Vec::new();
    for socket in upgrade.fits() {
        if !line.is_empty() {
            line.push(CarbonInline::text(" · "));
        }
        line.push(socket_term(strings, *socket));
    }
    if let Some(only) = upgrade.only() {
        let gun = strings.text(crate::garage::turret_label(only));
        let only = strings.plain("gun_building.only", &[("turret", CarbonInline::text(gun))]);
        line.push(CarbonInline::text(format!(" · {only}")));
    }
    line
}

pub(crate) fn sync_gun_building_view_model(
    mode: Res<GameMode>,
    loadout: Res<Loadout>,
    armory: Res<Armory>,
    utilities: Res<Utilities>,
    tuning: Res<WeaponTuning>,
    drag: Res<CarbonItemDrag>,
    buttons: Query<&BuildButton>,
    mut selection: ResMut<GunBuildingSelection>,
    mut view_model: ResMut<GunBuildingViewModel>,
) {
    let changed = mode.is_changed()
        || loadout.is_changed()
        || armory.is_changed()
        || utilities.is_changed()
        || tuning.is_changed()
        || drag.is_changed()
        || selection.is_changed();
    if !changed {
        return;
    }
    // Nothing left to hold once the last one is fitted.
    if let Some(Part::Upgrade(held)) = selection.held
        && armory.count(held) == 0
    {
        selection.held = None;
    }
    let source = drag.item.and_then(|item| buttons.get(item).ok()).copied();
    let dragged = source.and_then(|button| view_model.part(button));
    let carried = dragged.or(selection.held);
    let gun = mode.has_weapons().then_some(&loadout.gun);
    let mut nodes = tree::nodes(gun, &utilities, carried);
    let lifted = match source {
        Some(BuildButton::Node(index)) if index < nodes.len() => Some(index),
        _ => None,
    };
    let from = lifted.and_then(|index| match &nodes[index].place {
        Place::Socket(path) => Some(path.clone()),
        _ => None,
    });
    // A part cannot hang on itself.
    if let Some(from) = &from {
        for node in &mut nodes {
            node.accepts &= !matches!(&node.place, Place::Socket(path) if path.starts_with(from));
        }
    }
    let selected = selection
        .selected
        .as_ref()
        .and_then(|place| nodes.iter().position(|node| node.place == *place));
    if selected.is_none() && selection.selected.is_some() {
        selection.selected = None;
    }
    let node = selected.map(|index| &nodes[index]);

    let hovered = selection.hovered;
    let hovered_part = hovered.and_then(|button| view_model.part(button));
    let subject = match (dragged.or(hovered_part), hovered, node) {
        (Some(part), ..) => Subject::Part(part),
        (None, Some(BuildButton::Node(index)), _) if index < nodes.len() => describe(&nodes[index]),
        (None, _, _) if selection.held.is_some() => {
            selection.held.map_or(Subject::Hint, Subject::Part)
        }
        (None, _, Some(node)) => describe(node),
        _ => Subject::Hint,
    };

    // The part under consideration: carried onto a node, or pointed at in
    // the tray while a node is selected.
    let tray_part = match hovered {
        Some(BuildButton::Tray(_)) => hovered_part,
        _ => None,
    };
    let target = match hovered {
        Some(BuildButton::Node(index)) if carried.is_some() => nodes.get(index),
        _ => node,
    };
    let energy_after = match (gun, carried.or(tray_part), target.map(|node| &node.place)) {
        (Some(gun), Some(Part::Upgrade(upgrade)), Some(Place::Socket(path)))
            if takes(gun, path, upgrade) =>
        {
            match &from {
                Some(from) if path.starts_with(from) => None,
                Some(from) => Some(with_moved(gun, &nodes, from, path)),
                None => with_fitted(gun, path, upgrade),
            }
            .map(|gun| gun.energy_per_shot().ceil() as u32)
        }
        _ => None,
    };
    let next = GunBuildingViewModel {
        gun: gun.map(|gun| gun.kind),
        removable: node.is_some_and(|node| node.fitted.is_some()),
        tray: tray(&loadout, gun.map(|gun| gun.kind), &armory, &utilities, node),
        selected,
        hovered,
        carried,
        lifted,
        subject,
        energy: gun.map_or(0, |gun| gun.energy_per_shot().ceil() as u32),
        energy_after,
        budget: tuning.energy.floor() as u32,
        nodes,
    };
    view_model.set_if_neq(next);
}

fn describe(node: &TreeNode) -> Subject {
    match (&node.fitted, node.socket, &node.place) {
        (Some(part), ..) => Subject::Part(*part),
        (None, Some(socket), _) => Subject::Socket(socket),
        (None, None, Place::Slot(slot)) => Subject::Slot(*slot),
        _ => Subject::Gun,
    }
}

/// The parts for `node`, or with none selected (or the gun) every part the
/// player has: those the car can take first.
fn tray(
    loadout: &Loadout,
    gun: Option<TurretKind>,
    armory: &Armory,
    utilities: &Utilities,
    node: Option<&TreeNode>,
) -> Vec<TrayCard> {
    let place = node.map(|node| &node.place);
    let mut cards: Vec<TrayCard> = Vec::new();
    if gun.is_some() && matches!(place, None | Some(Place::Gun)) {
        cards.extend(loadout.owned().skip(1).map(|gun| TrayCard {
            part: Part::Gun(gun.kind),
            count: 1,
            usable: true,
        }));
    }
    if let Some(gun) = gun {
        let socket = node.and_then(|node| node.socket);
        cards.extend(
            Upgrade::ALL
                .into_iter()
                .filter(|upgrade| match place {
                    Some(Place::Slot(_)) => false,
                    Some(Place::Socket(_)) => {
                        socket.is_some_and(|socket| upgrade.fits_on(socket, gun))
                    }
                    Some(Place::Gun) | None => true,
                })
                .map(|upgrade| TrayCard {
                    part: Part::Upgrade(upgrade),
                    count: armory.count(upgrade),
                    usable: upgrade.only().is_none_or(|only| only == gun),
                })
                .filter(|card| card.count > 0),
        );
    }
    cards.extend(
        utilities
            .owned()
            .filter(|utility| match place {
                Some(Place::Slot(slot)) => utility.slot() == *slot,
                Some(Place::Gun | Place::Socket(_)) => false,
                None => true,
            })
            .map(|utility| TrayCard {
                part: Part::Utility(utility),
                count: 1,
                usable: !utilities.has_fitted(utility),
            }),
    );
    // Stable, so each group keeps the catalogue's order.
    cards.sort_by_key(|card| !card.usable);
    cards
}

impl GunBuildingViewModel {
    /// The part a button stands for.
    fn part(&self, button: BuildButton) -> Option<Part> {
        match button {
            BuildButton::Node(index) => self.nodes.get(index)?.fitted,
            BuildButton::Tray(index) => self.tray.get(index).map(|card| card.part),
            BuildButton::Remove | BuildButton::ShowAll => None,
        }
    }

    /// Whether a button's part can be dragged: loose ones the car can take,
    /// and what is on the tree.
    fn draggable(&self, button: BuildButton) -> bool {
        match button {
            BuildButton::Node(_) => self.part(button).is_some(),
            BuildButton::Tray(index) => self.tray.get(index).is_some_and(|card| card.usable),
            BuildButton::Remove | BuildButton::ShowAll => false,
        }
    }
}
