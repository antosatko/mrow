//! Sound files held as plain samples, and how they are played. The audio
//! library starts its resampling afresh at every small block of a file, a
//! faint skip dozens of times a second, so a clip bends its own pitch and
//! puts out `RATE`, which most sound cards run at.

use std::{
    num::NonZero,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    audio::{AudioSource, ChannelCount, Decodable, Sample, SampleRate, Source},
    prelude::*,
};

/// Samples per second that everything here puts out.
pub const RATE: u32 = 48_000;

pub const fn output_rate() -> SampleRate {
    NonZero::new(RATE).unwrap()
}

pub fn channel_count(channels: usize) -> ChannelCount {
    NonZero::new(channels as u16).unwrap_or(NonZero::<u16>::MIN)
}

/// A sound file. In stereo, left and right samples take turns.
#[derive(Asset, TypePath, Clone, Debug)]
pub struct Clip {
    pub samples: Arc<[i16]>,
    pub rate: u32,
    pub stereo: bool,
}

impl Clip {
    pub fn channels(&self) -> usize {
        1 + usize::from(self.stereo)
    }

    /// Its length, counting left and right as one.
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels()
    }

    /// One channel at `place` frames in, going round at the end if `endless`.
    pub fn at(&self, place: f64, channel: usize, endless: bool) -> f32 {
        let (count, step) = (self.frames(), self.channels());
        let first = place as isize;
        let near = [-1, 0, 1, 2].map(|away| {
            let i = first + away;
            if endless {
                level(self.samples[i.rem_euclid(count as isize) as usize * step + channel])
            } else {
                // Silence before the start and after the end.
                usize::try_from(i)
                    .ok()
                    .and_then(|i| self.samples.get(i * step + channel))
                    .map_or(0.0, |sample| level(*sample))
            }
        });
        between(near, place.fract() as f32)
    }

    pub fn floats(&self) -> Vec<f32> {
        self.samples.iter().map(|s| level(*s)).collect()
    }
}

fn level(sample: i16) -> f32 {
    f32::from(sample) / f32::from(i16::MAX)
}

/// Reads Ogg Vorbis into a `Clip`.
#[derive(Default, TypePath)]
pub struct ClipLoader;

impl AssetLoader for ClipLoader {
    type Asset = Clip;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Clip, std::io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let Some(length) = true_length(&bytes) else {
            return Err(std::io::Error::other("not an Ogg file"));
        };
        let decoder = AudioSource {
            bytes: bytes.into(),
        }
        .decoder();
        let rate = decoder.sample_rate().get();
        let channels = usize::from(decoder.channels().get());
        if channels > 2 {
            return Err(std::io::Error::other("more than two channels"));
        }
        let samples = decoder
            // The last block runs past the end, which a loop would repeat.
            .take(length * channels)
            .map(|sample| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
            .collect();
        Ok(Clip {
            samples,
            rate,
            stereo: channels == 2,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["ogg"]
    }
}

/// Samples in an Ogg Vorbis file, from the position its last page ends at.
fn true_length(bytes: &[u8]) -> Option<usize> {
    let page = bytes.windows(4).rposition(|four| four == b"OggS")?;
    let position = bytes.get(page + 6..page + 14)?.try_into().ok()?;
    usize::try_from(u64::from_le_bytes(position)).ok()
}

/// The value `t` of the way from `b` to `c`, on a smooth curve through all
/// four neighbours.
pub fn between([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let slope = 0.5 * (c - a);
    let bend = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let twist = 0.5 * (d - a) + 1.5 * (b - c);
    ((twist * t + bend) * t + slope) * t + b
}

/// Pitch and loudness of a playing clip, set by the game and followed by the
/// audio thread without steps.
#[derive(Debug)]
pub struct Knobs {
    speed: AtomicU32,
    volume: AtomicU32,
}

impl Knobs {
    pub fn new(speed: f32, volume: f32) -> Arc<Self> {
        Arc::new(Self {
            speed: speed.to_bits().into(),
            volume: volume.to_bits().into(),
        })
    }

    pub fn set(&self, speed: f32, volume: f32) {
        self.speed.store(speed.to_bits(), Ordering::Relaxed);
        self.volume.store(volume.to_bits(), Ordering::Relaxed);
    }

    fn read(&self) -> (f32, f32) {
        let [speed, volume] =
            [&self.speed, &self.volume].map(|knob| f32::from_bits(knob.load(Ordering::Relaxed)));
        (speed, volume)
    }
}

/// A clip as something to play, once or for ever. The endless kind is played
/// `ONCE` too: the library's own looping would keep a second copy.
#[derive(Asset, TypePath, Clone)]
pub struct ClipSound {
    pub clip: Clip,
    pub endless: bool,
    /// Where in it to begin, as a share of its length.
    pub from: f32,
    pub knobs: Arc<Knobs>,
}

impl Decodable for ClipSound {
    type Decoder = ClipStream;

    fn decoder(&self) -> ClipStream {
        let (speed, volume) = self.knobs.read();
        ClipStream {
            sound: self.clone(),
            place: f64::from(self.from) * self.clip.frames() as f64,
            channel: 0,
            speed,
            volume,
            wanted: (speed, volume),
            left: 0,
        }
    }
}

/// Samples between looks at the knobs, and how fast they are followed, per
/// second.
const LOOK_EVERY: u32 = 64;
const RESPONSE: f32 = 80.0;

pub struct ClipStream {
    sound: ClipSound,
    /// Exact: rounding here is heard as grit.
    place: f64,
    /// The one put out next.
    channel: usize,
    speed: f32,
    volume: f32,
    wanted: (f32, f32),
    left: u32,
}

impl Iterator for ClipStream {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let clip = &self.sound.clip;
        let count = clip.frames();
        if count == 0 || (self.place >= count as f64 && !self.sound.endless) {
            return None;
        }
        if self.channel == 0 {
            if self.left == 0 {
                self.left = LOOK_EVERY;
                self.wanted = self.sound.knobs.read();
            }
            self.left -= 1;
            let ease = RESPONSE / RATE as f32;
            self.speed += (self.wanted.0 - self.speed) * ease;
            self.volume += (self.wanted.1 - self.volume) * ease;
        }
        let out = clip.at(self.place, self.channel, self.sound.endless) * self.volume;
        self.channel += 1;
        if self.channel == clip.channels() {
            self.channel = 0;
            self.place += f64::from(self.speed) * f64::from(clip.rate) / f64::from(RATE);
            if self.sound.endless {
                self.place %= count as f64;
            }
        }
        Some(out)
    }
}

impl Source for ClipStream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        channel_count(self.sound.clip.channels())
    }

    fn sample_rate(&self) -> SampleRate {
        output_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
