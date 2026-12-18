//! Turns a baked sheet as read back from the GPU into mipmapped texels:
//! shrinks the supersampled bake, averages colour by coverage so edges
//! keep their colour, bleeds colour into empty texels so filtering finds no
//! black around the silhouette, and keeps each mip level's coverage at the
//! alpha cutoff equal to the full size's, so far trees do not thin out.

/// Alpha the imposter shader cuts at.
const CUTOFF: f32 = 0.5;
/// Texels colour bleeds out from the silhouette on each level.
const BLEED: u32 = 3;

/// One level of RGBA in linear light.
struct Level {
    width: u32,
    height: u32,
    texels: Vec<[f32; 4]>,
}

impl Level {
    fn at(&self, x: u32, y: u32) -> [f32; 4] {
        self.texels[(y.min(self.height - 1) * self.width + x.min(self.width - 1)) as usize]
    }

    /// Averages `factor` x `factor` blocks: colour weighted by coverage,
    /// coverage plainly.
    fn shrink(&self, factor: u32) -> Level {
        let (width, height) = ((self.width / factor).max(1), (self.height / factor).max(1));
        let mut texels = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0; 4];
                let mut plain = [0.0; 3];
                for dy in 0..factor {
                    for dx in 0..factor {
                        let t = self.at(x * factor + dx, y * factor + dy);
                        for c in 0..3 {
                            sum[c] += t[c] * t[3];
                            plain[c] += t[c];
                        }
                        sum[3] += t[3];
                    }
                }
                let n = (factor * factor) as f32;
                texels.push(if sum[3] > 0.0 {
                    [
                        sum[0] / sum[3],
                        sum[1] / sum[3],
                        sum[2] / sum[3],
                        sum[3] / n,
                    ]
                } else {
                    [plain[0] / n, plain[1] / n, plain[2] / n, 0.0]
                });
            }
        }
        Level {
            width,
            height,
            texels,
        }
    }

    /// Share of texels at or over `cutoff` once alpha is scaled by `scale`.
    fn coverage(&self, scale: f32) -> f32 {
        let over = self
            .texels
            .iter()
            .filter(|t| t[3] * scale >= CUTOFF)
            .count();
        over as f32 / self.texels.len().max(1) as f32
    }

    /// Scales alpha so `coverage` matches `target`.
    fn keep_coverage(&mut self, target: f32) {
        let (mut low, mut high) = (0.25f32, 8.0f32);
        for _ in 0..12 {
            let mid = (low + high) * 0.5;
            if self.coverage(mid) < target {
                low = mid;
            } else {
                high = mid;
            }
        }
        let scale = (low + high) * 0.5;
        for t in &mut self.texels {
            t[3] = (t[3] * scale).min(1.0);
        }
    }
}

/// Copies colour from covered texels into empty neighbours of both levels,
/// `BLEED` texels out, by the albedo's coverage.
fn bleed(albedo: &mut Level, normal: &mut Level) {
    let (w, h) = (albedo.width as i32, albedo.height as i32);
    let mut filled: Vec<bool> = albedo.texels.iter().map(|t| t[3] > 0.0).collect();
    for _ in 0..BLEED {
        let mut next = filled.clone();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                if filled[i] {
                    continue;
                }
                let mut a = [0.0; 3];
                let mut n = [0.0; 3];
                let mut count = 0.0;
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    let j = (ny * w + nx) as usize;
                    if filled[j] {
                        for c in 0..3 {
                            a[c] += albedo.texels[j][c];
                            n[c] += normal.texels[j][c];
                        }
                        count += 1.0;
                    }
                }
                if count > 0.0 {
                    for c in 0..3 {
                        albedo.texels[i][c] = a[c] / count;
                        normal.texels[i][c] = n[c] / count;
                    }
                    next[i] = true;
                }
            }
        }
        filled = next;
    }
}

/// Decodes read-back sRGB bytes, dropping each row's padding.
fn decode(data: &[u8], width: u32, height: u32) -> Level {
    let row = data.len() / height as usize;
    let to_linear = |b: u8| {
        let c = b as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let mut texels = Vec::with_capacity((width * height) as usize);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let p = &data[y * row + x * 4..][..4];
            texels.push([
                to_linear(p[0]),
                to_linear(p[1]),
                to_linear(p[2]),
                p[3] as f32 / 255.0,
            ]);
        }
    }
    Level {
        width,
        height,
        texels,
    }
}

/// Appends `level` as bytes; normals (`srgb` false) are written opaque.
fn encode(level: &Level, srgb: bool, out: &mut Vec<u8>) {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let to_srgb = |c: f32| {
        if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        }
    };
    for t in &level.texels {
        for &c in &t[..3] {
            out.push(byte(if srgb { to_srgb(c) } else { c }));
        }
        out.push(if srgb { byte(t[3]) } else { 255 });
    }
}

/// Whether a bake drew anything at all.
pub(super) fn drew(albedo: &[u8]) -> bool {
    albedo.chunks_exact(4).any(|p| p[3] > 0)
}

/// The finished mip chains of one sheet: albedo (sRGB, coverage in alpha)
/// and object-space normals (linear, opaque), from `width` x `height` bake
/// read-backs that are `supersample` times the final size.
pub(super) fn finish(
    albedo: &[u8],
    normal: &[u8],
    width: u32,
    height: u32,
    supersample: u32,
) -> (Vec<u8>, Vec<u8>, u32) {
    let mut a = decode(albedo, width, height).shrink(supersample);
    // Normals were written as linear values into an sRGB target, so
    // decoding restores them. Their alpha is 1 where drawn, like the
    // albedo's, so they average over the same texels.
    let mut n = decode(normal, width, height).shrink(supersample);
    let target = a.coverage(1.0);
    let levels = 32 - a.width.max(a.height).leading_zeros();
    let (mut albedo_out, mut normal_out) = (Vec::new(), Vec::new());
    for level in 0..levels {
        if level > 0 {
            // Normals average by the albedo's coverage before it is scaled.
            for (n, a) in n.texels.iter_mut().zip(&a.texels) {
                n[3] = a[3];
            }
            a = a.shrink(2);
            n = n.shrink(2);
            a.keep_coverage(target);
        }
        bleed(&mut a, &mut n);
        encode(&a, true, &mut albedo_out);
        encode(&n, false, &mut normal_out);
    }
    (albedo_out, normal_out, levels)
}
