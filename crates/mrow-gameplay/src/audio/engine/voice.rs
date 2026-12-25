//! The sound of an engine, played from recorded loops: each holds one engine
//! speed, and the two nearest the wanted speed are bent to its pitch and
//! blended. Plain signal code, no Bevy.

use std::{f32::consts::FRAC_PI_2, f32::consts::TAU, sync::Arc};

use crate::audio::clip::{RATE, between};

/// What makes one engine sound unlike another. Speeds are in cylinders fired
/// per second, the engine's strongest pitch.
#[derive(Clone, Copy, Debug)]
pub struct Character {
    pub idle: f32,
    pub redline: f32,
    /// File stem of its loops: `audio/<stem>-<n>.ogg`.
    pub stem: &'static str,
    /// The speed each loop holds, in rising order.
    pub loops: &'static [f32],
    /// Loops recorded coasting, by number. The rest were recorded pulling.
    /// With none, one set serves for both.
    pub coasting: &'static [usize],
    /// Evens out how loud the recordings are to the ear.
    pub level: f32,
}

/// A small four.
pub const HATCHBACK: Character = Character {
    idle: 37.0,
    redline: 158.0,
    stem: "engine-hatchback",
    loops: &[38.2, 53.7, 86.0, 109.6, 126.6, 151.0, 162.2],
    coasting: &[],
    level: 0.85,
};

/// A flat six.
pub const RALLY: Character = Character {
    idle: 54.0,
    redline: 240.0,
    stem: "engine-rally",
    loops: &[
        53.7, 95.5, 120.3, 125.4, 136.6, 164.3, 181.2, 208.7, 222.6, 255.5,
    ],
    coasting: &[],
    level: 1.4,
};

/// A flat four with open pipes: the flat six's recordings, played lower and
/// revved hard.
pub const BUGGY: Character = Character {
    idle: 44.0,
    redline: 205.0,
    level: 1.25,
    ..RALLY
};

/// A big V8, recorded both cruising and flat out. The first loop is its idle,
/// which belongs to both.
pub const TRUCK: Character = Character {
    idle: 52.0,
    redline: 180.0,
    stem: "engine-truck",
    loops: &[55.4, 119.1, 131.1, 145.6, 152.5, 158.3, 180.0, 182.1, 193.6],
    coasting: &[1, 2, 3, 5],
    level: 0.9,
};

/// A freight locomotive, one loop bent over a narrow range.
pub const DIESEL: Character = Character {
    idle: 30.0,
    redline: 46.0,
    stem: "engine-train",
    loops: &[40.0],
    coasting: &[],
    level: 1.0,
};

/// The ghost car's worn six, built by `tools/swamp_sounds.py`.
pub const GHOST: Character = Character {
    idle: 24.0,
    redline: 112.0,
    stem: "engine-ghost",
    loops: &[24.0, 50.0, 78.0, 112.0],
    coasting: &[],
    level: 1.0,
};

/// What the game asks of the engine right now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Demand {
    /// Share of the redline, 0 to a little over 1.
    pub rev: f32,
    /// How hard it pulls, 0 to 1.
    pub load: f32,
    /// How worn out it is, 0 to 1: worn engines miss beats.
    pub wear: f32,
}

/// One recorded engine speed, brought to unit loudness.
#[derive(Clone, Debug)]
pub struct Layer {
    speed: f32,
    /// Samples per second of the recording.
    rate: u32,
    samples: Arc<[f32]>,
}

impl Layer {
    pub fn new(speed: f32, rate: u32, mut samples: Vec<f32>) -> Self {
        let power = samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32;
        let gain = 1.0 / power.sqrt().max(1e-6);
        samples.iter_mut().for_each(|sample| *sample *= gain);
        Self {
            speed,
            rate,
            samples: samples.into(),
        }
    }
}

/// A layer being played, and how loud it is pulling and coasting.
struct Track {
    layer: Layer,
    pulls: bool,
    coasts: bool,
    /// Exact: rounding here is heard as grit.
    place: f64,
}

/// An engine's level when flat out at the redline.
const LOUDNESS: f32 = 0.26;
/// How fast revs and load reach the sound, per second: quick, but no steps.
const RESPONSE: f32 = 60.0;
/// Off the throttle, this much is heard only up to `MUFFLED` Hz.
const MUFFLED: f32 = 1500.0;

pub struct Voice {
    character: Character,
    tracks: Vec<Track>,
    now: Demand,
    muffled: f32,
    random: u32,
    /// The slow wander of a real engine's speed.
    wander: f32,
    drift: f32,
    /// Share of the way to the next firing, and how strongly this one fires.
    beat: f32,
    strength: f32,
    gate: f32,
}

impl Voice {
    pub fn new(character: Character, layers: &[Layer], seed: u32) -> Self {
        let mut voice = Self {
            character,
            tracks: Vec::new(),
            now: Demand {
                rev: character.idle / character.redline,
                ..Demand::default()
            },
            muffled: 0.0,
            random: seed.wrapping_mul(0x9e37_79b9) | 1,
            wander: 0.0,
            drift: 0.0,
            beat: 0.0,
            strength: 1.0,
            gate: 1.0,
        };
        for (i, layer) in layers.iter().enumerate() {
            if layer.samples.is_empty() {
                continue;
            }
            let both = character.coasting.is_empty() || i == 0;
            let coasting = character.coasting.contains(&i);
            // Loops start apart, so two of the same engine do not chime.
            let place = f64::from(voice.chance()) * (layer.samples.len() - 1) as f64;
            voice.tracks.push(Track {
                layer: layer.clone(),
                pulls: both || !coasting,
                coasts: both || coasting,
                place,
            });
        }
        voice
    }

    /// A random number from 0 to 1.
    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// The next sample.
    pub fn sample(&mut self, demand: Demand) -> f32 {
        const STEP: f32 = 1.0 / RATE as f32;
        let ease = RESPONSE * STEP;
        self.now.rev += (demand.rev - self.now.rev) * ease;
        self.now.load += (demand.load - self.now.load) * ease;
        let Demand { rev, load, .. } = self.now;
        self.wander += (self.drift - self.wander) * 6.0 * STEP;
        let speed = self.character.redline * rev.max(0.05) * (1.0 + self.wander);

        self.beat += speed * STEP;
        if self.beat >= 1.0 {
            self.beat -= 1.0;
            self.drift = (self.chance() - 0.5) * 0.03;
            let misses = self.chance() < demand.wear * 0.3;
            self.strength = if misses { 0.55 } else { 1.0 };
        }
        self.gate += (self.strength - self.gate) * 400.0 * STEP;

        let pulling = blend(&mut self.tracks, speed, load);
        self.muffled += (pulling - self.muffled) * (1.0 - (-TAU * MUFFLED * STEP).exp());
        let open = 0.7 + 0.3 * load;
        let sound = self.muffled + (pulling - self.muffled) * open;

        // The idle sits well under the redline, as the ear expects.
        let share = ((rev * self.character.redline - self.character.idle)
            / (self.character.redline - self.character.idle))
            .clamp(0.0, 1.0);
        let level = (0.56 + 0.2 * share + 0.24 * load) * (0.8 + 0.2 * share);
        let out = sound * level * self.gate * LOUDNESS * self.character.level;
        // Rounds off the odd peak.
        out / (1.0 + out * out).sqrt()
    }
}

/// Plays on every track near `speed`, and mixes them.
fn blend(tracks: &mut [Track], speed: f32, load: f32) -> f32 {
    let pull = side(tracks, speed, |track| track.pulls);
    let coast = side(tracks, speed, |track| track.coasts);
    let (pulling, coasting) = (load.max(0.0).sqrt(), (1.0 - load).max(0.0).sqrt());
    let mut out = 0.0;
    for (i, track) in tracks.iter_mut().enumerate() {
        let pulled = pull.gain(i) * pulling;
        let coasted = coast.gain(i) * coasting;
        // The same loop on both sides is one sound, not two.
        let gain = (pulled * pulled + coasted * coasted).sqrt();
        if gain == 0.0 {
            continue;
        }
        let samples = &track.layer.samples;
        let count = samples.len();
        let at = track.place as usize;
        let near = [count - 1, 0, 1, 2].map(|step| samples[(at + step) % count]);
        out += gain * between(near, track.place.fract() as f32);
        let step = speed / track.layer.speed * track.layer.rate as f32 / RATE as f32;
        track.place = (track.place + f64::from(step)) % count as f64;
    }
    out
}

/// The two tracks a speed falls between, and their gains.
struct Pair([(usize, f32); 2]);

impl Pair {
    fn gain(&self, track: usize) -> f32 {
        self.0
            .iter()
            .filter(|(i, _)| *i == track)
            .map(|(_, gain)| gain)
            .fold(0.0, |most, gain| gain.max(most))
    }
}

fn side(tracks: &[Track], speed: f32, belongs: impl Fn(&Track) -> bool) -> Pair {
    let mut below = None;
    let mut above = None;
    for (i, track) in tracks.iter().enumerate().filter(|(_, t)| belongs(t)) {
        if track.layer.speed <= speed {
            below = Some((i, track.layer.speed));
        } else if above.is_none() {
            above = Some((i, track.layer.speed));
        }
    }
    match (below, above) {
        (Some((a, low)), Some((b, high))) => {
            let (sin, cos) = ((speed / low).ln() / (high / low).ln() * FRAC_PI_2).sin_cos();
            Pair([(a, cos), (b, sin)])
        }
        (Some((only, _)), None) | (None, Some((only, _))) => Pair([(only, 1.0), (only, 1.0)]),
        (None, None) => Pair([(0, 0.0), (0, 0.0)]),
    }
}
