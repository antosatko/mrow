//! Gradient noise in single precision for rock solids, which need far more
//! samples than the rest of the land.

use crate::terrain::SplitMix;
use bevy::prelude::*;

/// One noise field, about -1 to 1.
pub(in crate::terrain) struct Field {
    order: [u8; 512],
}

impl Field {
    pub fn new(seed: u32) -> Self {
        let mut rng = SplitMix::new(seed, IVec2::new(0x5719, 0x1E5));
        let mut order = [0; 512];
        for (i, value) in order.iter_mut().take(256).enumerate() {
            *value = i as u8;
        }
        for i in (1..256).rev() {
            order.swap(i, (rng.unit() * (i + 1) as f32) as usize);
        }
        order.copy_within(0..256, 256);
        Self { order }
    }

    /// The field over a plane, in features about `size` metres wide.
    /// Different offsets give fields that do not look alike.
    pub fn flat(&self, at: Vec2, size: f32, offset: f32) -> f32 {
        let p = at / size + Vec2::new(offset, offset * -0.7);
        let cell = p.floor();
        let f = p - cell;
        let (x, y) = (cell.x as i32 as usize & 255, cell.y as i32 as usize & 255);
        let (a, b) = (self.order[x] as usize + y, self.order[x + 1] as usize + y);
        let corner = |hash: usize, x: f32, y: f32| {
            const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
            match self.order[hash] & 7 {
                0 => x,
                1 => -x,
                2 => y,
                3 => -y,
                4 => (x + y) * DIAGONAL,
                5 => (x - y) * DIAGONAL,
                6 => (y - x) * DIAGONAL,
                _ => -(x + y) * DIAGONAL,
            }
        };
        let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let low = lerp(corner(a, f.x, f.y), corner(b, f.x - 1.0, f.y), u.x);
        let high = lerp(
            corner(a + 1, f.x, f.y - 1.0),
            corner(b + 1, f.x - 1.0, f.y - 1.0),
            u.x,
        );
        lerp(low, high, u.y) * std::f32::consts::SQRT_2
    }

    /// The field in space.
    pub fn solid(&self, p: Vec3) -> f32 {
        let cell = p.floor();
        let f = p - cell;
        let wrap = |v: f32| v as i32 as usize & 255;
        let (x, y, z) = (wrap(cell.x), wrap(cell.y), wrap(cell.z));
        let order = |i: usize| self.order[i] as usize;
        let (a, b) = (order(x) + y, order(x + 1) + y);
        let (aa, ab, ba, bb) = (
            order(a) + z,
            order(a + 1) + z,
            order(b) + z,
            order(b + 1) + z,
        );
        let corner = |hash: usize, x: f32, y: f32, z: f32| {
            let h = self.order[hash] & 15;
            let u = if h < 8 { x } else { y };
            let v = match h {
                0..4 => y,
                12 | 14 => x,
                _ => z,
            };
            (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
        };
        let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let g = f - 1.0;
        let near = lerp(
            lerp(corner(aa, f.x, f.y, f.z), corner(ba, g.x, f.y, f.z), u.x),
            lerp(corner(ab, f.x, g.y, f.z), corner(bb, g.x, g.y, f.z), u.x),
            u.y,
        );
        let far = lerp(
            lerp(
                corner(aa + 1, f.x, f.y, g.z),
                corner(ba + 1, g.x, f.y, g.z),
                u.x,
            ),
            lerp(
                corner(ab + 1, f.x, g.y, g.z),
                corner(bb + 1, g.x, g.y, g.z),
                u.x,
            ),
            u.y,
        );
        lerp(near, far, u.z)
    }
}

pub(in crate::terrain) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The larger of two, rounded over `k` where they meet.
pub(in crate::terrain) fn smooth_max(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (a - b) / k).clamp(0.0, 1.0);
    b + (a - b) * h + k * h * (1.0 - h)
}

pub(in crate::terrain) fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    -smooth_max(-a, -b, k)
}

/// A draw between `low` and `high`.
pub(in crate::terrain) fn between(rng: &mut SplitMix, low: f32, high: f32) -> f32 {
    lerp(low, high, rng.unit())
}
