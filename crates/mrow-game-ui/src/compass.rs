//! The compass at the top of the HUD: which way the enemies are and where the
//! guide leads, as seen from the camera. Its ViewModel and projection.

use bevy::prelude::*;
use mrow_gameplay::{
    camera::GameplayCamera,
    car::Car,
    deliveries::Deliveries,
    navigation::{Destination, GuideState, Navigation},
    threats::Threats,
};
use mrow_ui::show_node;

use crate::hud_look::{ACTIVE, DANGER, HudIcon, IconParts, MUTED, goal_icon, show_icon};

/// Enemies shown at once, the nearest first.
pub(crate) const MARKS: usize = 8;
/// The compass's width in px, which stands for the full circle.
pub(crate) const WIDTH: f32 = 380.0;
/// The height of a mark in px for an enemy at this distance in metres and
/// beyond, and for one beside the car.
const FAR: f32 = 260.0;
const SMALL: f32 = 13.0;
const LARGE: f32 = 25.0;
pub(crate) const GOAL_SIZE: f32 = 23.0;
/// With the shade beside it.
pub(crate) const GOAL_WIDTH: f32 = 62.0;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CompassPart {
    /// The ticks and what is behind them, there while they have
    /// anything to show.
    #[default]
    Scale,
    Mark(usize),
    Goal,
    GoalIcon,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    /// Px from the compass's left end, whole.
    x: f32,
    size: f32,
    hunting: bool,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct CompassViewModel {
    marks: [Option<Mark>; MARKS],
    goal: Option<(HudIcon, Color, f32)>,
}

pub(crate) fn sync_compass_view_model(
    threats: Res<Threats>,
    (navigation, destination): (Res<Navigation>, Res<Destination>),
    deliveries: Res<Deliveries>,
    cars: Query<&Transform, With<Car>>,
    cameras: Query<&GlobalTransform, With<GameplayCamera>>,
    parts: Query<(), With<CompassPart>>,
    mut view_model: ResMut<CompassViewModel>,
) {
    let (Ok(car), Ok(camera)) = (cars.single(), cameras.single()) else {
        return;
    };
    // Races have none.
    if parts.is_empty() {
        return;
    }
    let view = camera.forward().xz();
    let place = |at: Vec3| {
        // X is east and Z south, so a positive angle is to the right.
        let angle = view.angle_to((at - car.translation).xz());
        let angle = if angle.is_finite() { angle } else { 0.0 };
        ((0.5 + angle / std::f32::consts::TAU) * WIDTH).round()
    };
    let mut near: Vec<_> = (threats.0.iter())
        .map(|threat| (threat, threat.at.distance(car.translation)))
        .collect();
    near.sort_by(|(a, a_off), (b, b_off)| (b.hunting.cmp(&a.hunting)).then(a_off.total_cmp(b_off)));
    let mut marks = [None; MARKS];
    for (mark, (threat, off)) in marks.iter_mut().zip(near) {
        let close = 1.0 - (off / FAR).min(1.0);
        *mark = Some(Mark {
            x: place(threat.at),
            size: if threat.hunting {
                (SMALL + (LARGE - SMALL) * close).round()
            } else {
                SMALL
            },
            hunting: threat.hunting,
        });
    }
    let goal = navigation.target.map(|goal| {
        let icon = goal_icon(goal, deliveries.haul.map(|haul| haul.job.cargo));
        let x = destination.0.map_or(WIDTH / 2.0, place);
        match navigation.state {
            GuideState::Searching => (icon, MUTED, WIDTH / 2.0),
            GuideState::Guiding => (icon, ACTIVE, x),
            GuideState::Behind => (HudIcon::TurnAround, ACTIVE, x),
            GuideState::NoWay => (HudIcon::NoWay, MUTED, WIDTH / 2.0),
        }
    });
    view_model.set_if_neq(CompassViewModel { marks, goal });
}

pub(crate) fn compass_projection(
    view_model: Res<CompassViewModel>,
    added: Query<(), Added<CompassPart>>,
    mut parts: Query<(&CompassPart, &mut Node, Option<IconParts>)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (part, mut node, image) in &mut parts {
        let put = |node: &mut Mut<Node>, left: f32| {
            if node.left != px(left) {
                node.left = px(left);
            }
        };
        match *part {
            CompassPart::Scale => {
                let shown = view_model.marks[0].is_some() || view_model.goal.is_some();
                show_node(&mut node, shown);
            }
            CompassPart::Mark(index) => {
                let mark = view_model.marks[index];
                show_node(&mut node, mark.is_some());
                let Some(mark) = mark else {
                    continue;
                };
                put(&mut node, mark.x - mark.size / 2.0);
                if node.width != px(mark.size) {
                    node.width = px(mark.size);
                    node.height = px(mark.size);
                }
                if let Some(mut image) = image {
                    let icon = if mark.hunting {
                        HudIcon::Hunting
                    } else {
                        HudIcon::Unaware
                    };
                    show_icon(&mut image, icon, DANGER);
                }
            }
            CompassPart::Goal => {
                show_node(&mut node, view_model.goal.is_some());
                if let Some((.., x)) = view_model.goal {
                    put(&mut node, x - GOAL_WIDTH / 2.0);
                }
            }
            CompassPart::GoalIcon => {
                if let (Some((icon, color, _)), Some(mut image)) = (view_model.goal, image) {
                    show_icon(&mut image, icon, color);
                }
            }
        }
    }
}
