//! The weapon HUD's ViewModel: the crosshair's hit marker (from
//! `WeaponHit`) and the gun's gauge (from `GunGauge`: heat,
//! charge, shells, or reload), and their projection.

use bevy::prelude::*;
use mrow_ui::CarbonTheme;

use mrow_gameplay::weapons::{GaugeKind, GunGauge, WeaponControls, WeaponHit};

/// Seconds the hit marker shows after a hit, and after a hit that knocked
/// something over.
const HIT_TIME: f32 = 0.2;
const TOPPLE_TIME: f32 = 0.45;
/// The railgun's charge colour.
const CHARGE: Color = Color::srgb(0.45, 0.82, 1.0);

/// How wide the crosshair stands (px), at ease and while the player aims, and
/// how fast it changes, per second.
pub(crate) const WIDE: f32 = 32.0;
const CLOSE: f32 = 22.0;
const CLOSING: f32 = 80.0;

/// What holds the arms of the crosshair apart.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct CrosshairFrame;

/// One of the four ticks of the hit marker.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct HitMarkerTick;

/// The gun gauge's track.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct GaugeTrack;

/// The filled part of the gun gauge.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct GaugeFill;

/// How long the hit marker has left.
#[derive(Resource, Debug, Default)]
pub(crate) struct HitMarker {
    remaining: f32,
    toppled: bool,
}

/// Display-only weapon HUD state.
#[derive(Resource, Debug, Default, PartialEq)]
pub(crate) struct WeaponHudViewModel {
    /// The gauge's kind and fill in whole percent.
    gauge: Option<(GaugeKind, u8)>,
    /// Hit marker opacity in percent, and whether it marks a topple.
    hit: u8,
    toppled: bool,
    /// How wide the crosshair stands (px).
    wide: f32,
}

pub(crate) fn sync_weapon_hud_view_model(
    time: Res<Time>,
    gauge: Res<GunGauge>,
    controls: Res<WeaponControls>,
    mut hits: MessageReader<WeaponHit>,
    mut marker: ResMut<HitMarker>,
    mut view_model: ResMut<WeaponHudViewModel>,
) {
    let mut any = false;
    let mut toppled = false;
    for hit in hits.read() {
        any = true;
        toppled |= hit.toppled;
    }
    if toppled {
        *marker = HitMarker {
            remaining: TOPPLE_TIME,
            toppled: true,
        };
    } else if any && !(marker.toppled && marker.remaining > HIT_TIME) {
        *marker = HitMarker {
            remaining: HIT_TIME,
            toppled: false,
        };
    }
    marker.remaining = (marker.remaining - time.delta_secs()).max(0.0);
    let duration = if marker.toppled {
        TOPPLE_TIME
    } else {
        HIT_TIME
    };
    let next = WeaponHudViewModel {
        gauge: gauge
            .0
            .map(|gauge| (gauge.kind, (gauge.fill.clamp(0.0, 1.0) * 100.0) as u8)),
        hit: (marker.remaining / duration * 100.0) as u8,
        toppled: marker.toppled,
        wide: {
            let wanted = if controls.steady { CLOSE } else { WIDE };
            let step = CLOSING * time.delta_secs();
            view_model.wide + (wanted - view_model.wide).clamp(-step, step)
        },
    };
    view_model.set_if_neq(next);
}

#[allow(clippy::type_complexity)]
pub(crate) fn weapon_hud_projection(
    view_model: Res<WeaponHudViewModel>,
    theme: Res<CarbonTheme>,
    added: Query<
        (),
        Or<(
            Added<CrosshairFrame>,
            Added<HitMarkerTick>,
            Added<GaugeTrack>,
            Added<GaugeFill>,
        )>,
    >,
    mut frames: Query<
        &mut Node,
        (
            With<CrosshairFrame>,
            Without<GaugeTrack>,
            Without<GaugeFill>,
        ),
    >,
    mut ticks: Query<&mut BackgroundColor, (With<HitMarkerTick>, Without<GaugeFill>)>,
    mut tracks: Query<&mut Node, (With<GaugeTrack>, Without<GaugeFill>)>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), (With<GaugeFill>, Without<GaugeTrack>)>,
) {
    if !view_model.is_changed() && added.is_empty() {
        return;
    }
    let base = if view_model.toppled {
        theme.danger
    } else {
        Color::WHITE
    };
    let tick = base.with_alpha(f32::from(view_model.hit) / 100.0);
    for mut background in &mut ticks {
        if background.0 != tick {
            background.0 = tick;
        }
    }
    for mut node in &mut frames {
        let wide = px(view_model.wide);
        if node.width != wide {
            node.width = wide;
            node.height = wide;
        }
    }
    for mut node in &mut tracks {
        let display = if view_model.gauge.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (mut node, mut background) in &mut fills {
        let Some((kind, share)) = view_model.gauge else {
            continue;
        };
        let color = match kind {
            GaugeKind::Heat if share >= 75 => theme.danger,
            GaugeKind::Heat => theme.warning,
            GaugeKind::Jammed => theme.danger,
            GaugeKind::Charge => CHARGE,
            GaugeKind::Shells => theme.ink,
            GaugeKind::Reload if share >= 100 => theme.positive,
            GaugeKind::Reload => theme.muted,
        };
        let width = percent(f32::from(share));
        if node.width != width {
            node.width = width;
        }
        if background.0 != color {
            background.0 = color;
        }
    }
}
