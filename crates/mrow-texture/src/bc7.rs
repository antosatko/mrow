//! BC7 blocks, all in mode 6: two RGBA ends of 7 bits a channel and a
//! shared lowest bit, and 16 steps between. The ends follow the direction the
//! texels vary in most and are then fitted to the steps chosen.

use crate::Texels;

/// The highest step. Steps lie evenly between the ends, to within half a
/// 64th.
const LAST: f32 = 15.0;
/// Rounds of finding the direction of most variation.
const POWER_ROUNDS: usize = 4;
/// Squared error of a block, over all channels, that is not worth fitting
/// further: one level in every colour channel of every texel.
const GOOD: f32 = 48.0;

type Colour = [f32; 4];
/// The texels' channels apart, which the compiler can work on side by side.
type Planes = [[f32; 16]; 4];

/// An end as stored: 7 bits a channel and the shared lowest bit.
#[derive(Clone, Copy)]
struct End {
    bits: [u8; 4],
    low: u8,
}

impl End {
    /// The nearest end to `colour`. Opaque blocks need the low bit set, or
    /// their alpha would come out at 254.
    fn new(colour: Colour, opaque: bool) -> Self {
        let with = |low: u8| {
            let mut error = 0.0;
            let bits = std::array::from_fn(|c| {
                let bits = ((colour[c] - f32::from(low)) * 0.5 + 0.5).clamp(0.0, 127.0) as u8;
                let off = f32::from(bits << 1 | low) - colour[c];
                error += off * off;
                bits
            });
            (Self { bits, low }, error)
        };
        let (set, set_error) = with(1);
        if opaque {
            return set;
        }
        let (clear, clear_error) = with(0);
        if clear_error < set_error { clear } else { set }
    }

    fn colour(self) -> Colour {
        self.bits.map(|bits| f32::from(bits << 1 | self.low))
    }
}

struct Fit {
    ends: [End; 2],
    steps: [f32; 16],
    error: f32,
}

pub(crate) fn block(texels: &Texels) -> [u8; 16] {
    let planes: Planes = std::array::from_fn(|c| std::array::from_fn(|i| f32::from(texels[i][c])));
    let opaque = texels.iter().all(|texel| texel[3] == 255);
    let mut best = fit(&planes, line(&planes), opaque);
    if best.error > GOOD
        && let Some(ends) = refit(&planes, &best.steps)
    {
        let refined = fit(&planes, ends, opaque);
        if refined.error < best.error {
            best = refined;
        }
    }
    pack(best)
}

/// The ends of the texels along the direction they vary in most.
fn line(planes: &Planes) -> [Colour; 2] {
    let mean = planes.map(|plane| plane.iter().sum::<f32>() / 16.0);
    let mut off = *planes;
    for (plane, mean) in off.iter_mut().zip(mean) {
        for v in plane {
            *v -= mean;
        }
    }
    let mut spread = [[0.0; 4]; 4];
    for a in 0..4 {
        for b in a..4 {
            let sum = (0..16).fold([0.0; 4], |mut sum: Colour, i| {
                sum[i % 4] += off[a][i] * off[b][i];
                sum
            });
            spread[a][b] = sum.iter().sum();
            spread[b][a] = spread[a][b];
        }
    }
    // Starts from the row of the channel that varies most, which cannot be
    // at right angles to the answer.
    let widest = (0..4)
        .max_by(|&a, &b| spread[a][a].total_cmp(&spread[b][b]))
        .unwrap_or(0);
    let mut axis = spread[widest];
    for _ in 0..POWER_ROUNDS {
        let next: Colour = std::array::from_fn(|a| dot(spread[a], axis));
        let largest = next.iter().fold(0.0f32, |most, v| most.max(v.abs()));
        if largest <= 0.0 {
            return [mean, mean];
        }
        axis = next.map(|v| v / largest);
    }
    let length = dot(axis, axis);
    if length <= 0.0 {
        return [mean, mean];
    }
    let along = share(&off, axis);
    let (low, high) = along.iter().fold((f32::MAX, f32::MIN), |(low, high), &v| {
        (
            if v < low { v } else { low },
            if v > high { v } else { high },
        )
    });
    [low, high].map(|along| std::array::from_fn(|c| mean[c] + axis[c] * along / length))
}

/// How far each texel lies along `axis`.
fn share(planes: &Planes, axis: Colour) -> [f32; 16] {
    let mut along = [0.0; 16];
    for (plane, axis) in planes.iter().zip(axis) {
        for (along, v) in along.iter_mut().zip(plane) {
            *along += v * axis;
        }
    }
    along
}

fn dot(a: Colour, b: Colour) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

/// Rounds the ends to what can be stored and picks each texel's step.
fn fit(planes: &Planes, ends: [Colour; 2], opaque: bool) -> Fit {
    let ends = ends.map(|end| End::new(end, opaque));
    let [from, to] = ends.map(End::colour);
    let along: Colour = std::array::from_fn(|c| to[c] - from[c]);
    let length = dot(along, along);
    let scale = if length > 0.0 { LAST / length } else { 0.0 };
    let start = dot(from, along);
    let mut steps = share(planes, along);
    for step in &mut steps {
        *step = ((*step - start) * scale + 0.5).clamp(0.0, LAST) as i32 as f32;
    }
    let mut errors = [0.0; 16];
    for c in 0..4 {
        for i in 0..16 {
            let off = from[c] + along[c] * steps[i] / LAST - planes[c][i];
            errors[i] += off * off;
        }
    }
    let error = errors.iter().sum();
    Fit { ends, steps, error }
}

/// The ends that suit the chosen steps best, by least squares; none when
/// every texel took the same step.
fn refit(planes: &Planes, steps: &[f32; 16]) -> Option<[Colour; 2]> {
    let to = steps.map(|step| step / LAST);
    let from = to.map(|to| 1.0 - to);
    let sum = |a: &[f32; 16], b: &[f32; 16]| -> f32 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
    let (aa, ab, bb) = (sum(&from, &from), sum(&from, &to), sum(&to, &to));
    let scale = aa * bb - ab * ab;
    (scale > 1e-3).then(|| {
        let sums = planes.map(|plane| (sum(&plane, &from), sum(&plane, &to)));
        [
            sums.map(|(from, to)| ((from * bb - to * ab) / scale).clamp(0.0, 255.0)),
            sums.map(|(from, to)| ((to * aa - from * ab) / scale).clamp(0.0, 255.0)),
        ]
    })
}

fn pack(fit: Fit) -> [u8; 16] {
    let (mut ends, mut steps) = (fit.ends, fit.steps.map(|step| step as u8));
    // The first step is stored without its top bit, which must be clear.
    if steps[0] >= 8 {
        ends.reverse();
        steps = steps.map(|step| 15 - step);
    }
    let mut bits = 1u128 << 6;
    let mut at = 7;
    let mut put = |value: u8, width: u32| {
        bits |= u128::from(value) << at;
        at += width;
    };
    for c in 0..4 {
        for end in ends {
            put(end.bits[c], 7);
        }
    }
    for end in ends {
        put(end.low, 1);
    }
    for (i, step) in steps.into_iter().enumerate() {
        put(step, if i == 0 { 3 } else { 4 });
    }
    bits.to_le_bytes()
}
