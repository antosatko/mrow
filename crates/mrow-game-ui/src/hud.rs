//! The driving HUD's middle: speed, durability, reactor energy and the gun,
//! from `CarTelemetry`, `CarDamage`, `WeaponEnergy` and `Loadout`, and whether
//! anything goes on that is worth showing the rest for.

use bevy::prelude::*;
use mrow_ui::show_node;

use crate::hud_look::{
    ACTIVE, DANGER, ENERGY, HULL, HudIcon, INK, IconParts, energy_fill, glow, hull_fill, low_fill,
    show_icon, spent_fill,
};
use mrow_gameplay::{
    GameMode, Siege,
    bosses::BossFight,
    car::{CarDamage, CarTelemetry},
    settings::PlayerSettings,
    threats::Threats,
    utilities::{Activation, Utilities, UtilitySlot, UtilitySlots},
    weapons::{Loadout, TurretKind, WeaponEnergy},
};

/// Durability and energy, in percent, up to which they count as low.
pub(crate) const LOW_HULL: u8 = 30;
const LOW_ENERGY: u8 = 15;
/// Seconds the details stay after the last thing happened, and the key hints
/// from the start of a drive.
const LINGER: f32 = 5.0;
const HINT_TIME: f32 = 25.0;
/// Sizes in px while something goes on, and while the player just drives.
pub(crate) const SPEED_SIZE: [f32; 2] = [46.0, 33.0];
pub(crate) const BAR_WIDTH: [f32; 2] = [146.0, 104.0];
pub(crate) const HULL_HEIGHT: [f32; 2] = [12.0, 4.0];
pub(crate) const ENERGY_HEIGHT: [f32; 2] = [10.0, 4.0];

/// A part of the middle the projection writes.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HudPart {
    #[default]
    Speed,
    /// The shade behind it all.
    Glow,
    HullIcon,
    HullTrack,
    HullFill,
    EnergyIcon,
    EnergyTrack,
    EnergyFill,
    Gun,
    /// Shown only while something goes on.
    Detail,
    /// The utilities' keys, at the start of a drive.
    Hint,
}

#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct HudViewModel {
    speed: String,
    /// Durability and reactor energy left, in whole percent.
    hull: u8,
    energy: u8,
    gun: TurretKind,
    pub(crate) busy: bool,
    hint: bool,
}

/// Seconds the details and the hint have left, and the durability last seen.
#[derive(Debug, Default)]
pub(crate) struct Attention {
    busy: f32,
    hint: f32,
    hull: u8,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_hud_view_model(
    time: Res<Time>,
    telemetry: Res<CarTelemetry>,
    settings: Res<PlayerSettings>,
    (damage, energy, loadout): (Res<CarDamage>, Res<WeaponEnergy>, Res<Loadout>),
    (threats, fight, siege): (Res<Threats>, Res<BossFight>, Res<Siege>),
    (mode, utilities, slots): (Res<GameMode>, Res<Utilities>, Res<UtilitySlots>),
    added: Query<(), (With<HudPart>, Added<HudPart>)>,
    mut attention: Local<Attention>,
    mut view_model: ResMut<HudViewModel>,
) {
    let hull = (damage.fraction() * 100.0).ceil() as u8;
    let energy = (energy.fraction() * 100.0).floor() as u8;
    if !added.is_empty() {
        *attention = Attention {
            hint: HINT_TIME,
            hull,
            ..default()
        };
    }
    let dt = time.delta_secs();
    attention.hint = (attention.hint - dt).max(0.0);
    let hurt = hull < attention.hull || hull <= LOW_HULL;
    attention.hull = hull;
    let in_use = UtilitySlot::ALL.into_iter().any(|slot| {
        let active = (utilities.fitted(slot))
            .is_some_and(|utility| utility.activation() != Activation::Passive);
        let state = &slots.0[slot.index()];
        active && (state.on || state.charge < 1.0)
    });
    let happening = mode.is_race()
        || hurt
        || energy < 100
        || threats.0.iter().any(|threat| threat.hunting)
        || fight.0.is_some()
        || siege.front().is_some()
        || in_use;
    attention.busy = if happening {
        LINGER
    } else {
        (attention.busy - dt).max(0.0)
    };
    let speed = settings.speed_unit.convert(telemetry.speed.abs()).round();
    view_model.set_if_neq(HudViewModel {
        speed: format!("{speed:.0}"),
        hull,
        energy,
        gun: loadout.gun.kind,
        busy: attention.busy > 0.0 || attention.hint > 0.0,
        hint: attention.hint > 0.0,
    });
}

#[allow(clippy::type_complexity)]
pub(crate) fn hud_projection(
    view_model: Res<HudViewModel>,
    added: Query<(), Added<HudPart>>,
    mut parts: Query<(
        &HudPart,
        &mut Node,
        Option<&mut Text>,
        Option<&mut TextFont>,
        Option<&mut TextColor>,
        Option<IconParts>,
        Option<&mut BackgroundGradient>,
    )>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let HudViewModel { hull, energy, .. } = *view_model;
    let (low, spent) = (hull <= LOW_HULL, energy <= LOW_ENERGY);
    let size = usize::from(!view_model.busy);
    for (part, mut node, text, font, color, image, gradient) in &mut parts {
        let track = |node: &mut Mut<Node>, height: f32| {
            let next = (px(BAR_WIDTH[size]), px(height));
            if (node.width, node.height) != next {
                (node.width, node.height) = next;
            }
        };
        let shade = |next: BackgroundGradient| {
            if let Some(mut gradient) = gradient {
                gradient.set_if_neq(next);
            }
        };
        let fill = |node: &mut Mut<Node>, share: u8| {
            let width = percent(f32::from(share));
            if node.width != width {
                node.width = width;
            }
        };
        match part {
            HudPart::Speed => {
                if let Some(mut text) = text
                    && text.0 != view_model.speed
                {
                    text.0.clone_from(&view_model.speed);
                }
                let next = FontSize::Px(SPEED_SIZE[size]);
                if let Some(mut font) = font
                    && font.font_size != next
                {
                    font.font_size = next;
                }
                if let Some(mut color) = color {
                    color.set_if_neq(TextColor(if low { DANGER } else { INK }));
                }
            }
            HudPart::HullIcon | HudPart::EnergyIcon | HudPart::Gun => {
                show_node(&mut node, view_model.busy);
                let Some(mut image) = image else {
                    continue;
                };
                let (icon, color) = match part {
                    HudPart::HullIcon => (HudIcon::Hull, if low { DANGER } else { HULL }),
                    HudPart::Gun => (HudIcon::Gun(view_model.gun), INK),
                    _ => (HudIcon::Reactor, if spent { ACTIVE } else { ENERGY }),
                };
                show_icon(&mut image, icon, color);
            }
            HudPart::HullTrack => track(&mut node, HULL_HEIGHT[size]),
            HudPart::EnergyTrack => track(&mut node, ENERGY_HEIGHT[size]),
            HudPart::HullFill => {
                fill(&mut node, hull);
                shade(if low { low_fill() } else { hull_fill() });
            }
            HudPart::EnergyFill => {
                fill(&mut node, energy);
                shade(if spent { spent_fill() } else { energy_fill() });
            }
            HudPart::Glow => shade(if view_model.busy {
                glow(345.0, 84.0)
            } else {
                glow(230.0, 52.0)
            }),
            HudPart::Detail => show_node(&mut node, view_model.busy),
            HudPart::Hint => show_node(&mut node, view_model.hint),
        }
    }
}
