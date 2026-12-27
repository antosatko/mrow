//! What the HUD shows of blows to the car (from `HitFlash`): the lit and dark
//! edges, the red ones of a car close to its end, the jolt of the gauges, and
//! the durability just lost.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::hud::LOW_HULL;
use mrow_gameplay::{GameMode, camera::flash::HitFlash, car::CarDamage, settings::PlayerSettings};

/// How far a hard blow throws the gauges, across and up (px).
const JOLT: Vec2 = Vec2::new(4.0, 2.5);
/// Seconds what was lost stays in the bar, and what of the bar then goes per
/// second.
const TRAIL_REST: f32 = 0.35;
const TRAIL_FALL: f32 = 0.35;
/// Seconds from one swell of the red edges to the next.
const SWELL: f32 = 1.5;

const FIRE: Color = Color::srgb(1.0, 0.235, 0.196);
const EMBER: Color = Color::srgb(0.639, 0.071, 0.18);
const DARK: Color = Color::srgb(0.0, 0.012, 0.03);
const BLAST: Color = Color::srgb(1.0, 0.925, 0.808);

/// A part of the HUD that answers blows.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FlashPart {
    /// Covers the whole view.
    #[default]
    Veil,
    /// What the jolt moves; nothing that reaches the edge of the screen.
    Gauges,
    /// The durability just lost.
    Trail,
}

/// Display-only state, all in whole percent but the jolt, in quarters of a px.
#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct FlashViewModel {
    sides: [u8; 4],
    pop: u8,
    daze: u8,
    danger: u8,
    jolt: (i8, i8),
    trail: u8,
}

/// The share of the bar the trail reaches, and how long it still rests.
#[derive(Debug, Default)]
pub(crate) struct Trail {
    reach: f32,
    rest: f32,
    hull: f32,
}

pub(crate) fn sync_flash_view_model(
    time: Res<Time>,
    flash: Res<HitFlash>,
    settings: Res<PlayerSettings>,
    (damage, mode): (Res<CarDamage>, Res<GameMode>),
    mut trail: Local<Trail>,
    mut view_model: ResMut<FlashViewModel>,
) {
    let (now, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    let strength = settings.hit_flash / 100.0;
    let percent = |share: f32| (share * strength * 100.0).round() as u8;

    let hull = damage.fraction();
    if hull < trail.hull {
        trail.rest = TRAIL_REST;
    }
    trail.hull = hull;
    trail.rest -= dt;
    if trail.rest <= 0.0 {
        trail.reach -= TRAIL_FALL * dt;
    }
    trail.reach = trail.reach.max(hull);

    let low = mode.takes_damage() && !damage.wrecked() && hull * 100.0 <= f32::from(LOW_HULL);
    let danger = if low {
        0.28 + 0.12 * (now * TAU / SWELL).sin()
    } else {
        0.0
    };
    let sway = flash.jolt * strength * 4.0;
    view_model.set_if_neq(FlashViewModel {
        sides: flash.sides.map(percent),
        pop: percent(flash.pop * 0.35),
        daze: percent(flash.daze * 0.9),
        danger: percent(danger),
        jolt: (
            ((now * 95.0).sin() * JOLT.x * sway) as i8,
            ((now * 78.0).cos() * JOLT.y * sway) as i8,
        ),
        trail: if strength > 0.0 {
            (trail.reach * 100.0).ceil() as u8
        } else {
            0
        },
    });
}

pub(crate) fn flash_projection(
    view_model: Res<FlashViewModel>,
    added: Query<(), Added<FlashPart>>,
    mut parts: Query<(
        &FlashPart,
        &mut Node,
        &mut UiTransform,
        Option<&mut BackgroundGradient>,
        Option<&mut BackgroundColor>,
    )>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (part, mut node, mut transform, gradient, color) in &mut parts {
        match part {
            FlashPart::Veil => {
                if let Some(mut gradient) = gradient {
                    gradient.set_if_neq(veil(&view_model));
                }
                if let Some(mut color) = color {
                    let pop = f32::from(view_model.pop) / 100.0;
                    color.set_if_neq(BackgroundColor(BLAST.with_alpha(pop)));
                }
            }
            FlashPart::Gauges => {
                let (x, y) = view_model.jolt;
                transform.set_if_neq(UiTransform::from_translation(Val2::px(
                    f32::from(x) / 4.0,
                    f32::from(y) / 4.0,
                )));
            }
            FlashPart::Trail => {
                let width = percent(f32::from(view_model.trail));
                if node.width != width {
                    node.width = width;
                }
            }
        }
    }
}

/// The edges that are lit now; none is drawn while nothing happens.
fn veil(view_model: &FlashViewModel) -> BackgroundGradient {
    let share = |percent: u8| f32::from(percent) / 100.0;
    let mut layers: Vec<Gradient> = Vec::new();
    if view_model.daze > 0 {
        layers.push(edges(DARK, share(view_model.daze), 20.0));
    }
    if view_model.danger > 0 {
        layers.push(edges(EMBER, share(view_model.danger), 34.0));
    }
    for (side, lit) in view_model.sides.into_iter().enumerate() {
        if lit > 0 {
            layers.push(glare(side, share(lit)));
        }
    }
    BackgroundGradient(layers)
}

/// `color` from the corners in, clear up to `clear` percent from the middle.
fn edges(color: Color, alpha: f32, clear: f32) -> Gradient {
    RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![
            ColorStop::new(color.with_alpha(0.0), percent(clear)),
            ColorStop::new(
                color.with_alpha(alpha * 0.5),
                percent((clear + 100.0) / 2.0),
            ),
            ColorStop::new(color.with_alpha(alpha), percent(100)),
        ],
    )
    .into()
}

/// Red light from beyond one side: front, right, rear or left.
fn glare(side: usize, alpha: f32) -> Gradient {
    let (at, size) = match side {
        0 => ((50.0, -32.0), (62.0, 55.0)),
        1 => ((118.0, 50.0), (34.0, 80.0)),
        // Reaches further in, past the shade behind the gauges.
        2 => ((50.0, 128.0), (80.0, 72.0)),
        _ => ((-18.0, 50.0), (34.0, 80.0)),
    };
    RadialGradient::new(
        UiPosition::TOP_LEFT.at(percent(at.0), percent(at.1)),
        RadialGradientShape::Ellipse(percent(size.0), percent(size.1)),
        vec![
            ColorStop::new(FIRE.with_alpha(alpha * 0.95), percent(45)),
            ColorStop::new(EMBER.with_alpha(alpha * 0.55), percent(70)),
            ColorStop::new(EMBER.with_alpha(0.0), percent(100)),
        ],
    )
    .into()
}
