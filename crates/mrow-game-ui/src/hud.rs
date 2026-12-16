//! The driving HUD's ViewModel: speed and distance labels derived from
//! `CarTelemetry` and the speed unit setting, the durability bar from
//! `CarDamage`, the energy bar from `WeaponEnergy`, and their projection.

use bevy::prelude::*;
use mrow_ui::{CarbonInline, CarbonStrings, CarbonTheme};

use mrow_gameplay::{
    car::{CarDamage, CarTelemetry},
    settings::PlayerSettings,
    weapons::WeaponEnergy,
};

#[derive(Component, Clone, Copy, Default)]
pub(super) struct SpeedText;

#[derive(Component, Clone, Copy, Default)]
pub(super) struct SpeedUnitText;

#[derive(Component, Clone, Copy, Default)]
pub(super) struct OdometerText;

/// The filled part of the durability bar.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct DurabilityFill;

/// The filled part of the reactor energy bar.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct EnergyFill;

/// Display-only HUD labels.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
pub(super) struct HudViewModel {
    speed: String,
    unit: String,
    odometer: String,
    /// Durability left, in whole percent.
    durability: u8,
    /// Reactor energy, in whole percent.
    energy: u8,
}

pub(super) fn sync_hud_view_model(
    telemetry: Res<CarTelemetry>,
    settings: Res<PlayerSettings>,
    strings: Res<CarbonStrings>,
    damage: Res<CarDamage>,
    energy: Res<WeaponEnergy>,
    mut view_model: ResMut<HudViewModel>,
) {
    if !telemetry.is_changed()
        && !settings.is_changed()
        && !strings.is_changed()
        && !damage.is_changed()
        && !energy.is_changed()
    {
        return;
    }
    let speed = settings.speed_unit.convert(telemetry.speed.abs()).round();
    let next = HudViewModel {
        speed: format!("{speed:.0}"),
        unit: strings.plain(&format!("hud.{}", settings.speed_unit.key()), &[]),
        odometer: strings.plain(
            "hud.odometer",
            &[(
                "distance",
                CarbonInline::text(format!("{:.1}", telemetry.odometer / 1000.0)),
            )],
        ),
        durability: (damage.fraction() * 100.0).ceil() as u8,
        energy: (energy.fraction() * 100.0).floor() as u8,
    };
    view_model.set_if_neq(next);
}

#[allow(clippy::type_complexity)]
pub(super) fn hud_projection(
    view_model: Res<HudViewModel>,
    theme: Res<CarbonTheme>,
    added: Query<
        (),
        Or<(
            Added<SpeedText>,
            Added<SpeedUnitText>,
            Added<OdometerText>,
            Added<DurabilityFill>,
            Added<EnergyFill>,
        )>,
    >,
    mut durability: Query<
        (&mut Node, &mut BackgroundColor),
        (With<DurabilityFill>, Without<EnergyFill>),
    >,
    mut energy: Query<
        (&mut Node, &mut BackgroundColor),
        (With<EnergyFill>, Without<DurabilityFill>),
    >,
    mut speed: Query<
        &mut Text,
        (
            With<SpeedText>,
            Without<SpeedUnitText>,
            Without<OdometerText>,
        ),
    >,
    mut unit: Query<
        &mut Text,
        (
            With<SpeedUnitText>,
            Without<SpeedText>,
            Without<OdometerText>,
        ),
    >,
    mut odometer: Query<
        &mut Text,
        (
            With<OdometerText>,
            Without<SpeedText>,
            Without<SpeedUnitText>,
        ),
    >,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let write = |text: &mut Text, value: &String| {
        if text.0 != *value {
            text.0.clone_from(value);
        }
    };
    for mut text in &mut speed {
        write(&mut text, &view_model.speed);
    }
    for mut text in &mut unit {
        write(&mut text, &view_model.unit);
    }
    for mut text in &mut odometer {
        write(&mut text, &view_model.odometer);
    }
    let share = view_model.durability;
    let color = match share {
        0..=25 => theme.danger,
        26..=55 => theme.warning,
        _ => theme.positive,
    };
    for (mut node, mut background) in &mut durability {
        let width = percent(f32::from(share));
        if node.width != width {
            node.width = width;
        }
        if background.0 != color {
            background.0 = color;
        }
    }
    let share = view_model.energy;
    for (mut node, mut background) in &mut energy {
        let width = percent(f32::from(share));
        if node.width != width {
            node.width = width;
        }
        if background.0 != theme.accent {
            background.0 = theme.accent;
        }
    }
}
