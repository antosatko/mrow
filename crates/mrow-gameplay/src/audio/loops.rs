//! Loops that follow the player's driving: tyres by the ground under them,
//! slides, wind, rain, and the gadgets and railgun at work. They pause while
//! physics is paused.

use std::sync::Arc;

use bevy::{audio::AudioSinkPlayback, prelude::*};
use mrow_core::state::AppState;

use super::{
    Mix, Sfx, SoundBank,
    clip::{Clip, ClipSound, Knobs},
};
use crate::{
    car::{Car, CarTelemetry, CarTuning, Wheel},
    terrain::{Footing, smoothstep},
    utilities::{Utility, UtilitySlots},
    weapons::{GaugeKind, GunGauge},
    weather::Weather,
};

/// How fast pitch and volume follow their targets, per second.
const RESPONSE: f32 = 9.0;
/// Loops quieter than this are paused, which costs nothing to run.
const SILENT: f32 = 0.002;

/// A loop's smoothed pitch and volume.
#[derive(Component)]
pub(super) struct LoopLevel {
    speed: f32,
    volume: f32,
    knobs: Arc<Knobs>,
}

/// A loop, silent until `LoopLevel::follow` is called. It begins at `from`,
/// a share of its length.
pub(super) fn looping(
    clip: Clip,
    sounds: &mut Assets<ClipSound>,
    from: f32,
    settings: PlaybackSettings,
) -> impl Bundle + use<> {
    let knobs = Knobs::new(1.0, 0.0);
    let sound = ClipSound {
        clip,
        endless: true,
        from,
        knobs: knobs.clone(),
    };
    let level = LoopLevel {
        speed: 1.0,
        volume: 0.0,
        knobs,
    };
    (AudioPlayer(sounds.add(sound)), settings, level)
}

impl LoopLevel {
    /// Eases the loop toward a pitch and volume.
    pub fn follow(
        &mut self,
        sink: &mut impl AudioSinkPlayback,
        speed: f32,
        volume: f32,
        mix: &Mix,
    ) {
        let ease = 1.0 - (-RESPONSE * mix.dt()).exp();
        self.speed += (speed - self.speed) * ease;
        self.volume += (volume - self.volume) * ease;
        if mix.paused() || (self.volume < SILENT && volume < SILENT) {
            sink.pause();
            return;
        }
        sink.play();
        self.knobs.set(self.speed, self.volume * mix.loops());
    }
}

/// One of the player car's loops, by its sound.
#[derive(Component)]
pub(super) struct CarLoop(Sfx);

const LOOPS: [Sfx; 12] = [
    Sfx::RollAsphalt,
    Sfx::RollGravel,
    Sfx::RollGrass,
    Sfx::RollMud,
    Sfx::Squeal,
    Sfx::Slide,
    Sfx::Wind,
    Sfx::Rain,
    Sfx::Charge,
    Sfx::Rocket,
    Sfx::Fan,
    Sfx::Shield,
];

pub(super) fn start(
    mut commands: Commands,
    cars: Query<(), With<Car>>,
    running: Query<&CarLoop>,
    bank: Option<Res<SoundBank>>,
    clips: Res<Assets<Clip>>,
    mut sounds: ResMut<Assets<ClipSound>>,
) {
    let (Some(bank), false) = (bank, cars.is_empty()) else {
        return;
    };
    for sfx in LOOPS {
        if !running.iter().any(|CarLoop(other)| *other == sfx)
            && let Some(clip) = bank.looping(sfx, &clips)
        {
            commands.spawn((
                looping(clip, &mut sounds, 0.0, PlaybackSettings::ONCE),
                CarLoop(sfx),
                DespawnOnExit(AppState::InGame),
            ));
        }
    }
}

/// How much each kind of ground is heard under the tyres.
#[derive(Clone, Copy, Default)]
struct Ground {
    paved: f32,
    loose: f32,
    grassy: f32,
    muddy: f32,
}

impl Ground {
    /// Told from how the ground drives: tarmac rolls freest, bare earth and
    /// sand grip less than grass, and mud drags most.
    fn under(footing: Footing, wet: f32, in_water: bool) -> Self {
        if in_water {
            return Self {
                muddy: 1.0,
                ..default()
            };
        }
        let paved = 1.0 - smoothstep(1.05, 1.5, footing.drag);
        let soft = smoothstep(4.0, 6.0, footing.drag);
        let muddy = smoothstep(7.5, 11.0, footing.drag).max(soft * wet);
        let rest = (1.0 - paved) * (1.0 - muddy);
        let loose = 1.0 - smoothstep(0.93, 0.995, footing.grip);
        Self {
            paved,
            loose: rest * loose,
            grassy: rest * (1.0 - loose),
            muddy: (1.0 - paved) * muddy,
        }
    }

    fn add(&mut self, other: Self, share: f32) {
        self.paved += other.paved * share;
        self.loose += other.loose * share;
        self.grassy += other.grassy * share;
        self.muddy += other.muddy * share;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mix: Mix,
    telemetry: Res<CarTelemetry>,
    tuning: Res<CarTuning>,
    gauge: Res<GunGauge>,
    slots: Res<UtilitySlots>,
    weather: Res<Weather>,
    cars: Query<(), With<Car>>,
    wheels: Query<(&Wheel, &ChildOf)>,
    mut loops: Query<(&CarLoop, &mut LoopLevel, &mut AudioSink)>,
) {
    let share = (telemetry.speed.abs() / tuning.top_speed.max(1.0)).clamp(0.0, 1.3);
    let wet = weather.wet();
    let mut ground = Ground::default();
    let mut slip: f32 = 0.0;
    for (wheel, parent) in &wheels {
        if wheel.grounded && cars.contains(parent.parent()) {
            ground.add(Ground::under(wheel.footing, wet, wheel.in_water), 0.25);
            slip = slip.max(wheel.slip);
        }
    }
    let charge = gauge
        .0
        .iter()
        .filter(|gauge| gauge.kind == GaugeKind::Charge)
        .map(|gauge| gauge.fill)
        .fold(0.0, f32::max);
    // Tyres come in at once and grow slowly.
    let rolling = share.sqrt() * smoothstep(0.0, 0.05, share);
    let pitch = 0.75 + 0.5 * share;
    let sliding = ((slip - 2.5) / 7.0).clamp(0.0, 1.0).sqrt();
    let on = |utility, volume| if slots.working(utility) { volume } else { 0.0 };

    // A tunnel throws the road's noise back and keeps the weather out.
    let inside = mix.inside();
    let walls = 1.0 + 0.6 * inside;

    for (CarLoop(sfx), mut level, mut sink) in &mut loops {
        let (speed, volume) = match sfx {
            Sfx::RollAsphalt => (pitch, 0.6 * rolling * ground.paved),
            Sfx::RollGravel => (pitch, 0.75 * rolling * ground.loose),
            Sfx::RollGrass => (pitch, 0.7 * rolling * ground.grassy),
            Sfx::RollMud => (pitch, 0.9 * rolling * ground.muddy),
            // Wet tarmac hisses more than it squeals.
            Sfx::Squeal => (
                0.88 + 0.2 * sliding,
                0.6 * sliding * ground.paved * (1.0 - 0.6 * wet),
            ),
            Sfx::Slide => (
                0.85 + 0.3 * share,
                0.7 * sliding * (1.0 - ground.paved * (1.0 - 0.6 * wet)),
            ),
            Sfx::Wind => (0.75 + 0.45 * share, 0.9 * share * share),
            Sfx::Rain => (1.0, 0.9 * weather.look().rain),
            Sfx::Charge => (0.7 + 0.9 * charge, 0.7 * charge.sqrt()),
            Sfx::Rocket => (0.95, on(Utility::RocketBoost, 0.8)),
            Sfx::Fan => (1.0, on(Utility::Suction, 0.7)),
            Sfx::Shield => (1.0, on(Utility::Shield, 0.8)),
            _ => continue,
        };
        let volume = match sfx {
            Sfx::Wind => volume * (1.0 - 0.4 * inside),
            Sfx::Rain => volume * (1.0 - inside),
            _ => volume * walls,
        };
        level.follow(&mut *sink, speed, volume, &mix);
    }
}
