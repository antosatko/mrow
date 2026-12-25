//! What the HUD shows of the ghost in the swamp: the dark edges and the word
//! while cables hold the car, what the ghost says and asks, and how its
//! errand stands. Their ViewModel and projection; the scene is
//! `screens/ghost_hud.rs`.

use bevy::prelude::*;
use mrow_gameplay::{Act, Fate, GhostLine, Grudge, Story, SwampEvent, car::Car, ui_stack::UiStack};
use mrow_ui::{CarbonInline, CarbonStrings};

use crate::strings::number;

/// How dark the edges are while cables hold the car, and at full strain.
const DARK: (f32, f32) = (0.72, 0.96);
/// Seconds the edges take to come and go, and the word stands large.
const FADE: f32 = 0.35;
const LARGE: f32 = 2.6;

/// A part of it the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GhostPart {
    #[default]
    Edges,
    HookedBox,
    Hooked,
    SpeechBox,
    Speech,
    ChoiceBox,
    ErrandBox,
    Errand,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct GhostHudViewModel {
    /// How dark the edges are, in hundredths.
    edges: u8,
    /// How large the word stands, in pixels; 0 without cables.
    hooked: u8,
    speech: Option<String>,
    asks: bool,
    errand: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_ghost_hud_view_model(
    time: Res<Time>,
    event: Res<SwampEvent>,
    story: Res<Story>,
    ui: Res<UiStack>,
    strings: Res<CarbonStrings>,
    cars: Query<&Transform, With<Car>>,
    mut shade: Local<f32>,
    mut held: Local<f32>,
    mut view_model: ResMut<GhostHudViewModel>,
) {
    let dt = time.delta_secs();
    let wanted = event
        .held()
        .map_or(0.0, |strain| DARK.0 + (DARK.1 - DARK.0) * strain);
    let step = dt / FADE;
    *shade += (wanted - *shade).clamp(-step, step);
    *held = if event.held().is_some() {
        *held + dt
    } else {
        0.0
    };
    let hooked = match *held {
        0.0 => 0,
        // It comes at the car, and then steps back.
        late if late < LARGE => (76.0 + 44.0 * (1.0 - late / 0.18).max(0.0)) as u8,
        _ => 30,
    };
    let speech = event
        .line()
        .map(|line| strings.text(&format!("ghost.line.{}", line.key())));
    let errand = cars
        .single()
        .ok()
        .and_then(|car| errand(&event, &story, car, &strings));
    view_model.set_if_neq(GhostHudViewModel {
        edges: (*shade * 100.0) as u8,
        hooked,
        speech,
        // A window takes the keys.
        asks: event.asks() && ui.is_empty(),
        errand,
    });
}

/// What there is to do for the ghost, and where.
fn errand(
    event: &SwampEvent,
    story: &Story,
    car: &Transform,
    strings: &CarbonStrings,
) -> Option<String> {
    let errand = story.errand.as_ref()?;
    // It says itself what there is to do before the HUD counts it out.
    let telling = match errand.grudge {
        Grudge::Untold => event.line() == Some(GhostLine::Thanks),
        Grudge::Told => event.line().is_some(),
        _ => false,
    };
    if telling {
        return None;
    }
    let toward = |at: Vec2| {
        let way = at - car.translation.xz();
        let turn = car.forward().xz().angle_to(way).to_degrees();
        let side = match turn {
            -45.0..=45.0 => "ahead",
            45.0..=135.0 => "right",
            -135.0..=-45.0 => "left",
            _ => "behind",
        };
        let side = strings.text(&format!("ghost.side.{side}"));
        [
            (
                "distance",
                number((way.length() / 10.0).round() as u32 * 10),
            ),
            ("side", CarbonInline::text(side)),
        ]
    };
    let spot = errand.spot.xz();
    let line = |key: &str, at: Vec2, more: Vec<(&'static str, CarbonInline)>| {
        let mut arguments = more;
        arguments.extend(toward(at));
        strings.plain(&format!("ghost.errand.{key}"), &arguments)
    };
    Some(match errand.grudge {
        Grudge::Untold => {
            let carried = errand.count(Fate::Carried);
            let have = carried + errand.count(Fate::Returned);
            let all = errand.parts.len();
            let count = vec![("have", number(have as u32)), ("all", number(all as u32))];
            let here = car.translation.xz();
            let nearest = event.sites().and_then(|sites| {
                (sites.iter().zip(errand.parts))
                    .filter(|(_, fate)| *fate == Fate::Lost)
                    .map(|(site, _)| site.xz())
                    .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
            });
            match nearest {
                Some(at) => line("parts", at, count),
                None if carried > 0 => line("return", spot, count),
                None => return None,
            }
        }
        Grudge::Told => strings.plain("ghost.errand.told", &[]),
        Grudge::Hunted { at, .. } => line("hunt", at, vec![]),
        Grudge::Fallen(at) => line("fallen", at, vec![]),
        Grudge::Carried => line("engine", spot, vec![]),
    })
    .filter(|_| !matches!(event.act(), Act::Fighting { .. }))
}

/// The edges' gradient, `dark` at the corners.
pub(crate) fn edges(dark: f32) -> BackgroundGradient {
    let shade = |share: f32| Color::srgba(0.0, 0.012, 0.03, dark * share);
    RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![
            ColorStop::new(shade(0.0), percent(34)),
            ColorStop::new(shade(0.55), percent(66)),
            ColorStop::new(shade(1.0), percent(100)),
        ],
    )
    .into()
}

#[allow(clippy::type_complexity)]
pub(crate) fn ghost_hud_projection(
    view_model: Res<GhostHudViewModel>,
    added: Query<(), Added<GhostPart>>,
    mut texts: Query<(&GhostPart, &mut Text, &mut TextFont)>,
    mut boxes: Query<(&GhostPart, &mut Node, Option<&mut BackgroundGradient>), Without<Text>>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    for (part, mut text, mut font) in &mut texts {
        let next = match part {
            GhostPart::Hooked => {
                let size = FontSize::Px(f32::from(view_model.hooked.max(1)));
                if font.font_size != size {
                    font.font_size = size;
                }
                continue;
            }
            GhostPart::Speech => view_model.speech.as_deref(),
            GhostPart::Errand => view_model.errand.as_deref(),
            _ => continue,
        };
        let next = next.unwrap_or("");
        if text.0 != next {
            next.clone_into(&mut text.0);
        }
    }
    for (part, mut node, gradient) in &mut boxes {
        let shown = match part {
            GhostPart::Edges => {
                let next = edges(f32::from(view_model.edges) / 100.0);
                if let Some(mut gradient) = gradient {
                    gradient.set_if_neq(next);
                }
                view_model.edges > 0
            }
            GhostPart::HookedBox => view_model.hooked > 0,
            GhostPart::SpeechBox => view_model.speech.is_some(),
            GhostPart::ChoiceBox => view_model.asks,
            GhostPart::ErrandBox => view_model.errand.is_some(),
            _ => continue,
        };
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
}
