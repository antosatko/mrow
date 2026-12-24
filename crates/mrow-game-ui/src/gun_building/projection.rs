//! Draws the designer's ViewModel: places the tree's cards and lines, and
//! writes every card, the tray, the details and the energy bar.

use bevy::{prelude::*, ui::InteractionDisabled};
use mrow_ui::{
    CarbonDragItem, CarbonHighlight, CarbonInline, CarbonReferenceIndex, CarbonReveal,
    CarbonRichText, CarbonStatus, CarbonStrings, CarbonTheme,
};

use super::{
    BuildButton, BuildLine, BuildPart, BuildText, FILTERS, Filter, GunBuildingViewModel, Subject,
    fits_line,
    tree::{Canvas, Part, Place, TreeNode},
    upgrade_name, utility_name,
};
use crate::{
    garage::turret_label,
    glossary::{slot_label, socket_highlight, socket_name, socket_term},
    shop::utility_kind,
    strings::number,
};

/// Thickness of the tree's lines and radius of their turns.
const LINE: f32 = 2.0;
const BEND: f32 = 9.0;

type Boxes = (
    &'static BuildPart,
    &'static mut Node,
    &'static mut Visibility,
    Option<&'static mut BackgroundColor>,
    Option<&'static mut BorderColor>,
);

#[allow(clippy::too_many_arguments)]
pub(crate) fn gun_building_projection(
    mut commands: Commands,
    view_model: Res<GunBuildingViewModel>,
    strings: Res<CarbonStrings>,
    index: Res<CarbonReferenceIndex>,
    reveal: Res<CarbonReveal>,
    theme: Res<CarbonTheme>,
    added: Query<(), Added<BuildText>>,
    mut boxes: Query<Boxes>,
    mut texts: Query<(&BuildText, &mut Text, &mut TextColor)>,
    mut lines: Query<(&BuildLine, &mut CarbonRichText)>,
    buttons: Query<(
        Entity,
        &BuildButton,
        Has<CarbonDragItem>,
        Has<InteractionDisabled>,
    )>,
) {
    if !view_model.is_changed() && !strings.is_changed() && added.is_empty() {
        return;
    }
    let vm = &*view_model;
    for (entity, button, draggable, disabled) in &buttons {
        let wanted = vm.draggable(*button);
        if wanted && !draggable {
            commands.entity(entity).insert(CarbonDragItem);
        } else if !wanted && draggable {
            commands.entity(entity).remove::<CarbonDragItem>();
        }
        let off = matches!(button, BuildButton::Tray(card) if vm.tray.get(*card).is_some_and(|card| !card.usable));
        if off && !disabled {
            commands.entity(entity).insert(InteractionDisabled);
        } else if !off && disabled {
            commands.entity(entity).remove::<InteractionDisabled>();
        }
    }
    let canvas = Canvas::of(&vm.nodes);
    for (part, mut node, mut visibility, background, border) in &mut boxes {
        let mut next = node.clone();
        let look = lay_out(*part, &mut next, vm, &canvas, &theme);
        next.display = if look.shown {
            Display::Flex
        } else {
            Display::None
        };
        if *node != next {
            *node = next;
        }
        visibility.set_if_neq(if look.shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let (Some(mut background), Some(color)) = (background, look.fill) {
            background.set_if_neq(BackgroundColor(color));
        }
        if let (Some(mut border), Some(color)) = (border, look.line) {
            border.set_if_neq(BorderColor::all(color));
        }
    }
    for (part, mut text, mut color) in &mut texts {
        let (value, tone) = write(*part, vm, &strings, &theme);
        if text.0 != value {
            text.0 = value;
        }
        color.set_if_neq(TextColor(tone));
    }
    for (line, mut content) in &mut lines {
        let rich =
            |key: &str, args: &[(&str, CarbonInline)]| strings.rich(key, &index, &reveal, args);
        content.set_if_neq(say(*line, vm, &strings, rich));
    }
}

/// How a box looks; colours are left alone where `None`.
#[derive(Default)]
struct Look {
    shown: bool,
    fill: Option<Color>,
    line: Option<Color>,
}

impl Look {
    fn shown(shown: bool) -> Self {
        Self { shown, ..default() }
    }
}

/// The colour a node keeps: its socket's, or the plain one of the car.
fn node_color(node: &TreeNode, theme: &CarbonTheme) -> Color {
    theme.highlight(node.socket.map_or(CarbonHighlight::Quiet, socket_highlight))
}

/// `color` as it is on `node`: while a part is carried, places it cannot go
/// step back. The part itself does not.
fn step_back(vm: &GunBuildingViewModel, node: &TreeNode, color: Color) -> Color {
    let lifted = vm.lifted.and_then(|index| vm.nodes.get(index));
    if vm.carried.is_some()
        && !node.accepts
        && lifted.is_none_or(|lifted| lifted.place != node.place)
    {
        color.with_alpha(color.alpha() * 0.3)
    } else {
        color
    }
}

fn lay_out(
    part: BuildPart,
    node: &mut Node,
    vm: &GunBuildingViewModel,
    canvas: &Canvas,
    theme: &CarbonTheme,
) -> Look {
    let place = |node: &mut Node, at: Vec2| {
        node.left = px(at.x);
        node.top = px(at.y);
    };
    match part {
        BuildPart::Canvas => {
            node.width = px(canvas.size.x);
            node.height = px(canvas.size.y);
            Look::shown(true)
        }
        BuildPart::Car => {
            place(node, canvas.car());
            Look::shown(true)
        }
        BuildPart::Card(index) => {
            let Some(card) = vm.nodes.get(index) else {
                return Look::default();
            };
            place(node, canvas.card(card));
            Look::shown(true)
        }
        BuildPart::Face(index) => {
            let Some(card) = vm.nodes.get(index) else {
                return Look::default();
            };
            let hovered = vm.hovered == Some(BuildButton::Node(index));
            let full = card.fitted.is_some() || card.place == Place::Gun;
            let fill = match (vm.selected == Some(index), card.accepts, hovered) {
                (true, ..) => theme.panel_raised,
                (_, true, true) => theme.panel_raised,
                (_, _, true) => theme.panel_alt.lighter(0.03),
                _ if full => theme.panel_alt,
                _ => theme.surface_deep,
            };
            let line = if vm.selected == Some(index) || card.accepts {
                theme.accent
            } else if full {
                theme.line_strong
            } else {
                theme.line
            };
            Look {
                shown: true,
                fill: Some(step_back(vm, card, fill)),
                line: Some(step_back(vm, card, line)),
            }
        }
        BuildPart::Edge(index) => Look {
            shown: index < vm.nodes.len(),
            fill: vm.nodes.get(index).map(|card| {
                let color = step_back(vm, card, node_color(card, theme));
                if card.fitted.is_some() || card.place == Place::Gun {
                    color
                } else {
                    color.with_alpha(0.4 * color.alpha())
                }
            }),
            line: None,
        },
        BuildPart::Stub(index) | BuildPart::Elbow(index) => {
            let Some(card) = vm.nodes.get(index) else {
                return Look::default();
            };
            let (from, to) = canvas.link(&vm.nodes, card);
            let turn = to.x - Canvas::TURN;
            let color = if card.fitted.is_some() {
                step_back(vm, card, node_color(card, theme))
            } else {
                theme.line_strong
            };
            if matches!(part, BuildPart::Stub(_)) {
                place(node, Vec2::new(from.x, from.y - LINE / 2.0));
                node.width = px(turn - from.x + LINE);
                // Siblings share the first half, so it takes no side.
                return Look {
                    shown: true,
                    fill: Some(theme.line_strong),
                    line: None,
                };
            }
            let down = to.y > from.y + 1.0;
            let up = to.y < from.y - 1.0;
            place(node, Vec2::new(turn, from.y.min(to.y) - LINE / 2.0));
            node.width = px(Canvas::TURN);
            node.height = px((to.y - from.y).abs() + LINE);
            node.border = UiRect {
                left: px(if down || up { LINE } else { 0.0 }),
                top: px(if down { 0.0 } else { LINE }),
                bottom: px(if down { LINE } else { 0.0 }),
                right: px(0),
            };
            node.border_radius = BorderRadius {
                top_left: if up { px(BEND) } else { px(0) }.into(),
                bottom_left: if down { px(BEND) } else { px(0) }.into(),
                ..BorderRadius::ZERO
            };
            Look {
                shown: true,
                fill: None,
                line: Some(color),
            }
        }
        BuildPart::Tray => Look::shown(true),
        BuildPart::TrayCard(index) => Look::shown(index < vm.tray.len()),
        BuildPart::TrayFace(index) => {
            let Some(card) = vm.tray.get(index) else {
                return Look::default();
            };
            let held = vm.carried == Some(card.part);
            let hovered = vm.hovered == Some(BuildButton::Tray(index));
            Look {
                shown: true,
                fill: Some(match (card.usable, held || hovered) {
                    (false, _) => theme.surface_deep,
                    (true, true) => theme.panel_raised,
                    (true, false) => theme.panel_alt,
                }),
                line: Some(if held { theme.accent } else { theme.line }),
            }
        }
        BuildPart::TrayEdge(index, edge) => {
            let color = match vm.tray.get(index).map(|card| card.part) {
                Some(Part::Upgrade(upgrade)) => upgrade
                    .fits()
                    .get(edge)
                    .map(|socket| theme.highlight(socket_highlight(*socket))),
                Some(Part::Utility(_) | Part::Gun(_)) => (edge == 0).then_some(theme.quiet),
                None => None,
            };
            Look {
                shown: color.is_some(),
                fill: color,
                line: None,
            }
        }
        BuildPart::TrayEmpty => Look::shown(vm.tray.is_empty()),
        BuildPart::Tab(index) => {
            let chosen = vm.filter == FILTERS[index];
            let hovered = vm.hovered == Some(BuildButton::Tab(index));
            Look {
                shown: vm.tabs[index].is_some(),
                fill: Some(if chosen || hovered {
                    theme.panel_raised
                } else {
                    theme.panel_alt
                }),
                line: Some(if chosen { theme.accent } else { theme.line }),
            }
        }
        BuildPart::Remove => Look::shown(vm.removable),
        BuildPart::EnergyFill => {
            node.width = percent(share(vm.energy, vm.budget));
            Look {
                shown: true,
                fill: Some(if vm.energy > vm.budget {
                    theme.danger
                } else {
                    theme.accent
                }),
                line: None,
            }
        }
        BuildPart::EnergyGhost => {
            let after = vm.energy_after.unwrap_or(0);
            node.width = percent(share(after, vm.budget));
            Look {
                shown: after > vm.energy,
                fill: Some(if after > vm.budget {
                    theme.danger.with_alpha(0.45)
                } else {
                    theme.accent.with_alpha(0.35)
                }),
                line: None,
            }
        }
    }
}

fn share(energy: u32, budget: u32) -> f32 {
    (100.0 * energy as f32 / budget.max(1) as f32).min(100.0)
}

fn part_name(strings: &CarbonStrings, part: Part) -> String {
    match part {
        Part::Upgrade(upgrade) => upgrade_name(strings, upgrade),
        Part::Utility(utility) => utility_name(strings, utility),
        Part::Gun(kind) => strings.text(turret_label(kind)),
    }
}

fn gun_name(vm: &GunBuildingViewModel, strings: &CarbonStrings) -> String {
    vm.gun
        .map_or_else(String::new, |gun| strings.text(turret_label(gun)))
}

fn write(
    part: BuildText,
    vm: &GunBuildingViewModel,
    strings: &CarbonStrings,
    theme: &CarbonTheme,
) -> (String, Color) {
    let nothing = (String::new(), theme.ink);
    match part {
        BuildText::Title => {
            let title = match vm.subject {
                Subject::Hint => strings.text("gun_building.how"),
                Subject::Part(part) => part_name(strings, part),
                Subject::Gun => gun_name(vm, strings),
                Subject::Socket(socket) => socket_name(strings, socket),
                Subject::Slot(slot) => strings.text(slot_label(slot)),
            };
            let color = match vm.subject {
                Subject::Socket(socket) => theme.highlight(socket_highlight(socket)),
                _ => theme.ink,
            };
            (title, color)
        }
        BuildText::Tab(index) => {
            let count = vm.tabs[index].unwrap_or(0);
            let (name, color) = match FILTERS[index] {
                Filter::All => (strings.text("gun_building.all"), theme.ink),
                Filter::Gun => (strings.text("gun_building.guns"), theme.ink),
                Filter::Socket(socket) => (
                    socket_name(strings, socket),
                    theme.highlight(socket_highlight(socket)),
                ),
                Filter::Slot(slot) => (strings.text(slot_label(slot)), theme.ink),
            };
            let color = if count == 0 {
                color.with_alpha(0.45)
            } else {
                color
            };
            (format!("{name} {count}"), color)
        }
        BuildText::NodeTag(index) => vm.nodes.get(index).map_or(nothing, |node| {
            let tag = match (&node.place, node.socket) {
                (_, Some(socket)) => socket_name(strings, socket),
                (Place::Slot(slot), _) => strings.text(slot_label(*slot)),
                _ => strings.text("gun_building.gun"),
            };
            (tag, step_back(vm, node, node_color(node, theme)))
        }),
        BuildText::NodeName(index) => {
            vm.nodes
                .get(index)
                .map_or(nothing, |node| match node.fitted {
                    Some(part) => (part_name(strings, part), step_back(vm, node, theme.ink)),
                    None if node.place == Place::Gun => {
                        (gun_name(vm, strings), step_back(vm, node, theme.ink))
                    }
                    None if node.accepts => (strings.text("gun_building.fit_here"), theme.accent),
                    None => (
                        strings.text("gun_building.empty"),
                        step_back(vm, node, theme.quiet),
                    ),
                })
        }
        BuildText::TrayTag(index) => vm.tray.get(index).map_or(nothing, |card| {
            let tag = match card.part {
                Part::Upgrade(upgrade) => upgrade
                    .fits()
                    .iter()
                    .map(|socket| socket_name(strings, *socket))
                    .collect::<Vec<_>>()
                    .join(" · "),
                Part::Utility(utility) => strings.text(slot_label(utility.slot())),
                Part::Gun(_) => strings.text("gun_building.gun"),
            };
            (tag, theme.quiet)
        }),
        BuildText::TrayName(index) => vm.tray.get(index).map_or(nothing, |card| {
            let color = if card.usable { theme.ink } else { theme.quiet };
            (part_name(strings, card.part), color)
        }),
        BuildText::TrayCount(index) => vm.tray.get(index).map_or(nothing, |card| {
            let note = match card.part {
                Part::Upgrade(_) if card.count > 1 => {
                    strings.plain("gun_building.count", &[("count", number(card.count))])
                }
                Part::Utility(_) if !card.usable => strings.text("gun_building.fitted"),
                _ => String::new(),
            };
            (note, theme.accent)
        }),
    }
}

fn say(
    line: BuildLine,
    vm: &GunBuildingViewModel,
    strings: &CarbonStrings,
    rich: impl Fn(&str, &[(&str, CarbonInline)]) -> CarbonRichText,
) -> CarbonRichText {
    let against = |energy: u32| {
        let status = if energy > vm.budget {
            CarbonStatus::Danger
        } else {
            CarbonStatus::Positive
        };
        CarbonInline::Status(energy.to_string(), status)
    };
    match line {
        BuildLine::Energy => {
            let key = if vm.energy > vm.budget {
                "gun_building.energy_over"
            } else {
                "gun_building.energy"
            };
            rich(
                key,
                &[
                    ("energy", against(vm.energy)),
                    ("budget", number(vm.budget)),
                ],
            )
        }
        BuildLine::Kind => match vm.subject {
            Subject::Part(Part::Upgrade(upgrade)) => CarbonRichText(fits_line(strings, upgrade)),
            Subject::Part(Part::Utility(utility)) => CarbonRichText(utility_kind(strings, utility)),
            Subject::Part(Part::Gun(_)) => rich("gun_building.about.gun", &[]),
            _ => CarbonRichText::default(),
        },
        BuildLine::Body => match vm.subject {
            Subject::Hint if vm.gun.is_some() => rich("gun_building.hint", &[]),
            Subject::Hint => rich("gun_building.hint_utilities", &[]),
            Subject::Part(Part::Upgrade(upgrade)) => {
                rich(&format!("upgrade.{}.description", upgrade.key()), &[])
            }
            Subject::Part(Part::Utility(utility)) => {
                rich(&format!("utility.{}.description", utility.key()), &[])
            }
            Subject::Part(Part::Gun(kind)) => {
                rich(&format!("garage.turret_description.{}", kind.key()), &[])
            }
            Subject::Gun => vm.gun.map_or_else(CarbonRichText::default, |gun| {
                rich(&format!("garage.turret_description.{}", gun.key()), &[])
            }),
            Subject::Socket(socket) => rich(
                &format!("gun_building.about.{}", socket.key()),
                &[("socket", socket_term(strings, socket))],
            ),
            Subject::Slot(_) => rich("gun_building.about.slot", &[]),
        },
        BuildLine::Change => vm
            .energy_after
            .map_or_else(CarbonRichText::default, |after| {
                let key = if after > vm.budget {
                    "gun_building.change_over"
                } else {
                    "gun_building.change"
                };
                rich(
                    key,
                    &[
                        ("before", number(vm.energy)),
                        ("after", against(after)),
                        ("budget", number(vm.budget)),
                    ],
                )
            }),
    }
}
