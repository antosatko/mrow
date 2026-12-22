//! The echo inside a tunnel: the walls close by throw a sound back at once,
//! then its length rings on, darker every time. Plain signal code, no Bevy.

/// Samples per second this is worked out at.
pub const RATE: u32 = 44_100;

/// Seconds the ringing takes to die away.
pub const RING: f32 = 1.9;
/// The paths a sound takes back and forth (ms), chosen not to line up.
const PATHS: [f32; 6] = [37.3, 43.7, 52.1, 61.3, 71.9, 83.3];
/// Short passes (ms) that blur the single echoes into one ring.
const BLURS: [f32; 2] = [7.9, 2.9];
const BLUR: f32 = 0.6;
/// The first slaps off the walls: delay (ms) and level.
const SLAPS: [(f32, f32); 2] = [(11.0, 0.5), (23.0, 0.35)];
/// How much of the high end each pass along the tunnel loses.
const DARKENING: f32 = 0.42;
/// Brings the ring to about the level of a steady sound put in.
const LEVEL: f32 = 0.2;

struct Delay {
    line: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(ms: f32) -> Self {
        let length = (ms * 0.001 * RATE as f32) as usize;
        Self {
            line: vec![0.0; length.max(1)],
            at: 0,
        }
    }

    fn oldest(&self) -> f32 {
        self.line[self.at]
    }

    fn push(&mut self, sample: f32) {
        self.line[self.at] = sample;
        self.at = (self.at + 1) % self.line.len();
    }
}

struct Path {
    delay: Delay,
    /// Level kept each time along.
    keep: f32,
    dark: f32,
}

pub struct Echo {
    paths: [Path; 6],
    blurs: [Delay; 2],
    slaps: [(Delay, f32); 2],
    /// Samples until the ring has died, when there is nothing to work out.
    ringing: u32,
}

impl Echo {
    pub fn new() -> Self {
        Self {
            paths: PATHS.map(|ms| Path {
                delay: Delay::new(ms),
                keep: 10f32.powf(-3.0 * ms * 0.001 / RING),
                dark: 0.0,
            }),
            blurs: BLURS.map(Delay::new),
            slaps: SLAPS.map(|(ms, level)| (Delay::new(ms), level)),
            ringing: 0,
        }
    }

    /// What comes back as `sample` goes out.
    pub fn sample(&mut self, sample: f32) -> f32 {
        if sample != 0.0 {
            self.ringing = (RATE as f32 * RING * 1.2) as u32;
        } else if self.ringing == 0 {
            return 0.0;
        } else {
            self.ringing -= 1;
        }
        let mut slapped = 0.0;
        for (delay, level) in &mut self.slaps {
            slapped += delay.oldest() * *level;
            delay.push(sample);
        }
        let mut ring = 0.0;
        for path in &mut self.paths {
            let back = path.delay.oldest();
            path.dark += (back - path.dark) * (1.0 - DARKENING);
            path.delay.push(sample + path.dark * path.keep);
            ring += back;
        }
        for blur in &mut self.blurs {
            let old = blur.oldest();
            let new = ring + old * BLUR;
            blur.push(new);
            ring = old - new * BLUR;
        }
        slapped + ring * LEVEL
    }
}
