//! The designer's input. A place and a part can be picked in either order,
//! or a part dragged onto its place; both end in the same requests.

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Activate};
use mrow_ui::CarbonItemDropped;

use super::{
    BuildButton, BuildPart, GunBuildingSelection, GunBuildingViewModel,
    tree::{Part, Place, TreeNode, branch},
};
use mrow_gameplay::{
    utilities::{SlotRequest, SlotRequests},
    weapons::{BuildRequest, BuildRequests},
};

pub(crate) fn track_hovered_part(
    buttons: Query<(&BuildButton, &Hovered)>,
    mut selection: ResMut<GunBuildingSelection>,
) {
    let hovered = buttons
        .iter()
        .find(|(_, hovered)| hovered.get())
        .map(|(button, _)| *button);
    if selection.hovered != hovered {
        selection.hovered = hovered;
    }
}

/// Asks for `part` at `node`, first taking out what is there.
fn fit(node: &TreeNode, part: Part, builds: &mut BuildRequests, slots: &mut SlotRequests) {
    match (part, &node.place) {
        (Part::Upgrade(upgrade), Place::Socket(path)) => {
            if node.fitted.is_some() {
                builds.0.push(BuildRequest::Remove { path: path.clone() });
            }
            builds.0.push(BuildRequest::Fit {
                path: path.clone(),
                upgrade,
            });
        }
        (Part::Utility(wanted), Place::Slot(_)) => slots.0.push(SlotRequest::Fit(wanted)),
        (Part::Gun(kind), Place::Gun) => builds.0.push(BuildRequest::Mount(kind)),
        _ => {}
    }
}

/// Asks for what is fitted at `place` to come off.
fn take_out(place: &Place, builds: &mut BuildRequests, slots: &mut SlotRequests) {
    match place {
        Place::Socket(path) => builds.0.push(BuildRequest::Remove { path: path.clone() }),
        Place::Slot(slot) => slots.0.push(SlotRequest::Clear(*slot)),
        Place::Gun => {}
    }
}

/// Whether `node` has a place for `part`, whatever is carried.
fn has_place(vm: &GunBuildingViewModel, node: &TreeNode, part: Part) -> bool {
    node.fitted != Some(part)
        && match (part, &node.place) {
            (Part::Upgrade(upgrade), Place::Socket(_)) => node
                .socket
                .zip(vm.gun)
                .is_some_and(|(socket, gun)| upgrade.fits_on(socket, gun)),
            (Part::Utility(utility), Place::Slot(slot)) => utility.slot() == *slot,
            (Part::Gun(kind), Place::Gun) => vm.gun != Some(kind),
            _ => false,
        }
}

pub(crate) fn activate_build_button(
    activate: On<Activate>,
    buttons: Query<&BuildButton>,
    view_model: Res<GunBuildingViewModel>,
    mut selection: ResMut<GunBuildingSelection>,
    mut builds: ResMut<BuildRequests>,
    mut slots: ResMut<SlotRequests>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let vm = &*view_model;
    match *button {
        BuildButton::Node(index) => {
            let Some(node) = vm.nodes.get(index) else {
                return;
            };
            let held = selection.held.take();
            if let Some(part) = held.filter(|_| node.accepts) {
                fit(node, part, &mut builds, &mut slots);
                selection.selected = Some(node.place.clone());
            } else {
                // A second pick lets go of it.
                let again = selection.selected.as_ref() == Some(&node.place);
                selection.selected = (!again).then(|| node.place.clone());
            }
        }
        BuildButton::Tray(index) => {
            let Some(card) = vm.tray.get(index).filter(|card| card.usable) else {
                return;
            };
            let selected = vm.selected.and_then(|index| vm.nodes.get(index));
            // A utility and a gun have only one place to go.
            let only = vm.nodes.iter().find(|node| {
                !matches!(node.place, Place::Socket(_)) && has_place(vm, node, card.part)
            });
            if let Some(node) = selected
                .filter(|node| has_place(vm, node, card.part))
                .or(only)
            {
                fit(node, card.part, &mut builds, &mut slots);
                selection.held = None;
            } else {
                let again = selection.held == Some(card.part);
                selection.held = (!again).then_some(card.part);
            }
        }
        BuildButton::Remove => {
            if let Some(place) = &selection.selected {
                take_out(place, &mut builds, &mut slots);
            }
        }
        BuildButton::ShowAll => {
            selection.selected = None;
            selection.held = None;
        }
    }
}

/// A part was dropped on a node, or a fitted one on the tray.
pub(crate) fn drop_part(
    dropped: On<CarbonItemDropped>,
    buttons: Query<&BuildButton>,
    parts: Query<&BuildPart>,
    view_model: Res<GunBuildingViewModel>,
    mut selection: ResMut<GunBuildingSelection>,
    mut builds: ResMut<BuildRequests>,
    mut slots: ResMut<SlotRequests>,
) {
    let vm = &*view_model;
    let (Ok(button), Ok(target)) = (buttons.get(dropped.item), parts.get(dropped.target)) else {
        return;
    };
    let Some(part) = vm.part(*button) else {
        return;
    };
    selection.held = None;
    // Where it is dragged from, if from the tree.
    let taken = match button {
        BuildButton::Node(index) => vm.nodes.get(*index).map(|node| &node.place),
        _ => None,
    };
    match *target {
        BuildPart::Tray => {
            if let Some(place) = taken {
                take_out(place, &mut builds, &mut slots);
            }
        }
        // The selection stays, so the tray keeps its parts for the next drag.
        BuildPart::Card(index) => {
            let Some(node) = vm.nodes.get(index).filter(|node| has_place(vm, node, part)) else {
                return;
            };
            match (taken, &node.place) {
                (Some(Place::Socket(from)), Place::Socket(to)) => {
                    // A part cannot hang on itself.
                    if !to.starts_with(from) {
                        move_branch(vm, from, to, &mut builds);
                    }
                }
                _ => fit(node, part, &mut builds, &mut slots),
            }
        }
        _ => {}
    }
}

/// Asks for the part at `from`, and all that hangs on it, to go to `to`.
/// What finds no socket there stays in the stash.
fn move_branch(vm: &GunBuildingViewModel, from: &[u8], to: &[u8], builds: &mut BuildRequests) {
    builds.0.push(BuildRequest::Remove {
        path: from.to_vec(),
    });
    builds.0.push(BuildRequest::Remove { path: to.to_vec() });
    for (path, upgrade) in branch(&vm.nodes, from) {
        builds.0.push(BuildRequest::Fit {
            path: [to, &path].concat(),
            upgrade,
        });
    }
}
