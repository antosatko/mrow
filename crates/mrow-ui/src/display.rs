//! Showing and hiding a node without marking an unchanged one as changed.

use bevy::prelude::*;

/// Lays `node` out as a flex box while `shown`, and leaves it out otherwise.
pub fn show_node(node: &mut Mut<Node>, shown: bool) {
    set_display(node, if shown { Display::Flex } else { Display::None });
}

/// Gives `node` this `display` if it has another. It takes the `Mut` itself:
/// a plain `&mut Node` would count as a change whether or not it is written.
pub fn set_display(node: &mut Mut<Node>, display: Display) {
    if node.display != display {
        node.display = display;
    }
}
