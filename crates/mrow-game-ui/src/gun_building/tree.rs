//! The designer's tree: the car's places for parts as nodes (the front slot,
//! the gun and its sockets, the back slot), which of them take the part being
//! carried, and where each is drawn. It grows from the car to the right, a
//! column per level; leaves take a row each and a parent sits in the middle
//! of its children.

use bevy::math::Vec2;
use mrow_gameplay::{
    utilities::{Utilities, Utility, UtilitySlot},
    weapons::{MountedTurret, Socket, SocketPath, TurretKind, Upgrade},
};

/// Nodes authored in the window: both slots, the gun, and its five sockets
/// with chains down to the deepest level, as no upgrade opens more than one.
pub(crate) const NODES: usize = 28;

/// Size of a node's card, and from one card to the next.
pub(crate) const CARD: Vec2 = Vec2::new(154.0, 48.0);
const STEP: Vec2 = Vec2::new(182.0, 56.0);
/// Size of the car's picture at the root (the shape of `PREVIEW_SIZE`).
pub(crate) const CAR: Vec2 = Vec2::new(300.0, 187.5);
/// Space round the tree.
const MARGIN: f32 = 14.0;
const GAP: f32 = STEP.x - CARD.x;
/// The deepest column of a gun's tree.
const COLUMNS: f32 = 6.0;

/// Something that can be fitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Upgrade(Upgrade),
    Utility(Utility),
    /// Another gun the player owns.
    Gun(TurretKind),
}

/// Where on the car something is fitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Gun,
    Socket(SocketPath),
    Slot(UtilitySlot),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TreeNode {
    pub place: Place,
    /// The node it hangs on; none for the ones on the car itself.
    pub parent: Option<usize>,
    pub socket: Option<Socket>,
    pub fitted: Option<Part>,
    /// The carried part can go here, in place of what is fitted.
    pub accepts: bool,
    /// Column and row.
    at: Vec2,
}

/// Whether `upgrade` can go in the socket at `path`, replacing what is there.
pub(crate) fn takes(gun: &MountedTurret, path: &[u8], upgrade: Upgrade) -> bool {
    gun.build.node(path).is_some_and(|node| {
        upgrade.fits_on(node.socket, gun.kind)
            && node.fitted.as_ref().map(|fitted| fitted.upgrade) != Some(upgrade)
    })
}

/// What hangs at `from` and beyond, as paths from there, each after what it
/// hangs on.
fn branch(nodes: &[TreeNode], from: &[u8]) -> Vec<(SocketPath, Upgrade)> {
    nodes
        .iter()
        .filter_map(|node| match (&node.place, node.fitted) {
            (Place::Socket(path), Some(Part::Upgrade(upgrade))) => {
                Some((path.strip_prefix(from)?.to_vec(), upgrade))
            }
            _ => None,
        })
        .collect()
}

/// A gun as a change would leave it, and what to fit where to get there once
/// the places concerned are cleared.
pub(crate) struct Refit {
    pub gun: MountedTurret,
    pub fitted: Vec<(SocketPath, Upgrade)>,
}

impl Refit {
    /// Clears those places and fits what it can of `wanted`, in order.
    fn of(gun: &MountedTurret, clear: [&[u8]; 2], wanted: Vec<(SocketPath, Upgrade)>) -> Self {
        let mut gun = gun.clone();
        for path in clear {
            gun.build.remove(path);
        }
        let mut left_out: Vec<SocketPath> = Vec::new();
        let mut fitted = Vec::new();
        for (path, upgrade) in wanted {
            // What hung on a part left out has nothing to hang on.
            if !left_out.iter().any(|out| path.starts_with(out))
                && gun.build.fit(gun.kind, &path, upgrade)
            {
                fitted.push((path, upgrade));
            } else {
                left_out.push(path);
            }
        }
        Self { gun, fitted }
    }
}

/// The gun with `upgrade` at `to`, coming from the socket `from` or loose.
/// Two fitted parts change places if they can. Either way what hangs on them
/// stays on the gun wherever a socket still takes it.
pub(crate) fn refit(
    gun: &MountedTurret,
    nodes: &[TreeNode],
    upgrade: Upgrade,
    from: Option<&[u8]>,
    to: &[u8],
) -> Refit {
    let there = branch(nodes, to);
    let on = |base: &[u8], parts: Vec<(SocketPath, Upgrade)>| {
        parts
            .into_iter()
            .map(|(path, upgrade)| ([base, &path].concat(), upgrade))
            .collect::<Vec<_>>()
    };
    let mut moved = match from {
        Some(from) => on(to, branch(nodes, from)),
        None => vec![(to.to_vec(), upgrade)],
    };
    let clear = [from.unwrap_or(to), to];
    let swapped = from
        .zip(there.first().map(|(_, upgrade)| *upgrade))
        .map(|(from, other)| {
            let wanted = if from.starts_with(to) {
                // One hangs on the other: only the two change places.
                on(to, there.clone())
                    .into_iter()
                    .map(|(path, part)| match path {
                        path if path == to => (path, upgrade),
                        path if path == from => (path, other),
                        path => (path, part),
                    })
                    .collect()
            } else {
                [moved.clone(), on(from, there.clone())].concat()
            };
            Refit::of(gun, clear, wanted)
        });
    let left_behind = on(to, there)
        .into_iter()
        .filter(|(path, _)| path != to && from.is_none_or(|from| !path.starts_with(from)));
    moved.extend(left_behind);
    let replaced = Refit::of(gun, clear, moved);
    match swapped {
        Some(swapped) if swapped.fitted.len() >= replaced.fitted.len() => swapped,
        _ => replaced,
    }
}

/// The car's nodes, each after its parent. `gun` is none in modes without.
pub(crate) fn nodes(
    gun: Option<&MountedTurret>,
    utilities: &Utilities,
    carried: Option<Part>,
) -> Vec<TreeNode> {
    let slot = |slot: UtilitySlot| {
        let fitted = utilities.fitted(slot);
        TreeNode {
            place: Place::Slot(slot),
            parent: None,
            socket: None,
            fitted: fitted.map(Part::Utility),
            accepts: matches!(carried, Some(Part::Utility(utility))
                if utility.slot() == slot && fitted != Some(utility)),
            at: Vec2::ZERO,
        }
    };
    let mut nodes = vec![slot(UtilitySlot::Front)];
    if let Some(gun) = gun {
        nodes.push(TreeNode {
            place: Place::Gun,
            parent: None,
            socket: None,
            fitted: None,
            accepts: matches!(carried, Some(Part::Gun(kind)) if kind != gun.kind),
            at: Vec2::ZERO,
        });
        for walked in gun.build.walk() {
            let above = &walked.path[..walked.path.len() - 1];
            let parent = nodes.iter().position(|node| match &node.place {
                Place::Gun => above.is_empty(),
                Place::Socket(path) => path == above,
                Place::Slot(_) => false,
            });
            nodes.push(TreeNode {
                parent,
                socket: Some(walked.node.socket),
                fitted: walked
                    .node
                    .fitted
                    .as_ref()
                    .map(|fitted| Part::Upgrade(fitted.upgrade)),
                accepts: matches!(carried, Some(Part::Upgrade(upgrade))
                    if takes(gun, &walked.path, upgrade)),
                at: Vec2::new(walked.path.len() as f32, 0.0),
                place: Place::Socket(walked.path),
            });
        }
    }
    nodes.push(slot(UtilitySlot::Back));
    arrange(&mut nodes);
    nodes
}

/// Gives leaves a row each, in order, then centres parents on their children.
fn arrange(nodes: &mut [TreeNode]) {
    let mut row = 0.0;
    for index in 0..nodes.len() {
        if !nodes.iter().any(|node| node.parent == Some(index)) {
            nodes[index].at.y = row;
            row += 1.0;
        }
    }
    // Children come after their parent, so theirs are settled first.
    for index in (0..nodes.len()).rev() {
        let mut rows = nodes
            .iter()
            .filter(|node| node.parent == Some(index))
            .map(|node| node.at.y);
        if let Some(first) = rows.next() {
            nodes[index].at.y = (first + rows.last().unwrap_or(first)) / 2.0;
        }
    }
}

/// Where everything is drawn on the canvas, in UI units.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Canvas {
    pub size: Vec2,
    /// Middle of the first row.
    top: f32,
}

impl Canvas {
    pub fn of(nodes: &[TreeNode]) -> Self {
        let rows = nodes.iter().map(|node| node.at.y).fold(0.0, f32::max) + 1.0;
        let columns = if nodes.iter().any(|node| node.place == Place::Gun) {
            COLUMNS
        } else {
            1.0
        };
        let height = (rows * STEP.y).max(CAR.y) + 2.0 * MARGIN;
        Self {
            size: Vec2::new(MARGIN + CAR.x + columns * STEP.x + MARGIN, height),
            top: (height - (rows - 1.0) * STEP.y) / 2.0,
        }
    }

    /// The car picture's top left corner.
    pub fn car(&self) -> Vec2 {
        Vec2::new(MARGIN, (self.size.y - CAR.y) / 2.0)
    }

    /// The middle of a card's left edge.
    fn entry(&self, node: &TreeNode) -> Vec2 {
        Vec2::new(
            MARGIN + CAR.x + GAP + node.at.x * STEP.x,
            self.top + node.at.y * STEP.y,
        )
    }

    /// A card's top left corner.
    pub fn card(&self, node: &TreeNode) -> Vec2 {
        self.entry(node) - Vec2::new(0.0, CARD.y / 2.0)
    }

    /// Where the line to a node leaves its parent (or the car), and where it
    /// arrives.
    pub fn link(&self, nodes: &[TreeNode], node: &TreeNode) -> (Vec2, Vec2) {
        let from = match node.parent.and_then(|parent| nodes.get(parent)) {
            Some(parent) => self.entry(parent) + Vec2::new(CARD.x, 0.0),
            None => Vec2::new(MARGIN + CAR.x, self.size.y / 2.0),
        };
        (from, self.entry(node))
    }

    /// Where a line turns, halfway across the gap before a card.
    pub const TURN: f32 = GAP / 2.0;
}
