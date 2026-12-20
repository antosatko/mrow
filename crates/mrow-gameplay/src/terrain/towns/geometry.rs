//! Polygon helpers for laying out towns. Outlines run so that their inside is
//! on the `perp()` side of each edge, which makes their `area` positive.

use bevy::prelude::*;

pub(super) fn area(p: &[Vec2]) -> f32 {
    (0..p.len())
        .map(|i| (p[i] - p[0]).perp_dot(p[(i + 1) % p.len()] - p[0]))
        .sum::<f32>()
        / 2.0
}

pub(super) fn perimeter(p: &[Vec2]) -> f32 {
    (0..p.len())
        .map(|i| p[i].distance(p[(i + 1) % p.len()]))
        .sum()
}

pub(super) fn centroid(p: &[Vec2]) -> Vec2 {
    let (mut sum, mut total) = (Vec2::ZERO, 0.0);
    for i in 0..p.len() {
        let (a, b) = (p[i] - p[0], p[(i + 1) % p.len()] - p[0]);
        let cross = a.perp_dot(b);
        sum += (a + b) * cross;
        total += cross;
    }
    if total.abs() < 1e-6 {
        p[0]
    } else {
        p[0] + sum / (3.0 * total)
    }
}

pub(super) fn inside(p: &[Vec2], at: Vec2) -> bool {
    let mut inside = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// How far `at` is inside the polygon's edge; negative outside.
pub(super) fn depth(p: &[Vec2], at: Vec2) -> f32 {
    let edge = (0..p.len())
        .map(|i| segment_distance(at, p[i], p[(i + 1) % p.len()]))
        .fold(f32::INFINITY, f32::min);
    if inside(p, at) { edge } else { -edge }
}

pub(super) fn segment_distance(at: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let t = ((at - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
    at.distance(a + along * t)
}

/// Where `a`-`b` crosses `c`-`d`, as the share of the way along each.
pub(super) fn crossing(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> Option<(f32, f32)> {
    let (r, s, q) = (b - a, d - c, c - a);
    let k = r.perp_dot(s);
    if k.abs() < 1e-7 {
        return None;
    }
    let (t, u) = (q.perp_dot(s) / k, q.perp_dot(r) / k);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// The smallest box around an outline that is aligned with one of its edges.
pub(super) struct OrientedBox {
    /// Unit vector along the long side.
    pub along: Vec2,
    low: Vec2,
    /// Length of the long side, then the short one.
    pub size: Vec2,
}

impl OrientedBox {
    pub fn around(p: &[Vec2]) -> Option<Self> {
        let mut best: Option<Self> = None;
        for i in 0..p.len() {
            let edge = p[(i + 1) % p.len()] - p[i];
            if edge.length() < 4.0 {
                continue;
            }
            let along = edge.normalize();
            let (mut low, mut high) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
            for q in p {
                let q = Vec2::new(q.dot(along), along.perp_dot(*q));
                low = low.min(q);
                high = high.max(q);
            }
            let size = high - low;
            if best
                .as_ref()
                .is_none_or(|b| size.x * size.y < b.size.x * b.size.y)
            {
                best = Some(Self { along, low, size });
            }
        }
        best.map(|b| {
            if b.size.x >= b.size.y {
                return b;
            }
            Self {
                along: b.along.perp(),
                low: Vec2::new(b.low.y, -b.low.x - b.size.x),
                size: b.size.yx(),
            }
        })
    }

    /// The point a share `x` along the long side and `y` along the short one.
    pub fn at(&self, x: f32, y: f32) -> Vec2 {
        let q = self.low + self.size * Vec2::new(x, y);
        self.along * q.x + self.along.perp() * q.y
    }

    /// The middles of `n` by `n` cells that lie inside `p`.
    pub fn samples(&self, n: usize, p: &[Vec2]) -> Vec<Vec2> {
        let share = |i: usize| (i as f32 + 0.5) / n as f32;
        (0..n * n)
            .map(|i| self.at(share(i % n), share(i / n)))
            .filter(|at| inside(p, *at))
            .collect()
    }
}

/// `p` without the points that stray less than `tolerance` from the line.
pub(super) fn simplify(p: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut keep = vec![false; p.len()];
    keep[0] = true;
    keep[p.len() - 1] = true;
    let mut open = vec![(0, p.len() - 1)];
    while let Some((a, b)) = open.pop() {
        let far = (a + 1..b)
            .map(|i| (segment_distance(p[i], p[a], p[b]), i))
            .max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((distance, i)) = far
            && distance > tolerance
        {
            keep[i] = true;
            open.extend([(a, i), (i, b)]);
        }
    }
    p.iter()
        .zip(keep)
        .filter_map(|(p, keep)| keep.then_some(*p))
        .collect()
}

/// A corner of an inset outline, and whether the side it starts lies on a
/// street.
#[derive(Clone, Copy)]
pub(super) struct Corner {
    pub at: Vec2,
    pub street: bool,
}

/// `p` moved inwards by its own distance per edge; `None` if nothing is
/// left. A dead end shows as a slit, out and back along one edge, and gets a
/// square cap at its tip.
pub(super) fn inset(p: &[Vec2], widths: &[(f32, bool)]) -> Option<Vec<Corner>> {
    #[derive(Clone, Copy)]
    struct Line {
        start: Vec2,
        end: Vec2,
        along: Vec2,
        width: f32,
        street: bool,
    }
    let mut lines = Vec::with_capacity(p.len() + 2);
    let edges: Vec<Line> = (0..p.len())
        .filter_map(|i| {
            let (start, end) = (p[i], p[(i + 1) % p.len()]);
            let along = (end - start).try_normalize()?;
            (start.distance(end) > 0.05).then_some(Line {
                start,
                end,
                along,
                width: widths[i].0,
                street: widths[i].1,
            })
        })
        .collect();
    for (i, a) in edges.iter().enumerate() {
        let b = edges[(i + 1) % edges.len()];
        lines.push(*a);
        if a.along.dot(b.along) < -0.5 && a.along.perp_dot(b.along) < 0.02 {
            lines.push(Line {
                start: a.end,
                along: (b.along - a.along).perp().normalize_or_zero(),
                width: a.width.max(b.width),
                ..*a
            });
        }
    }
    // Sides squeezed out by their neighbours turn backwards: drop the worst
    // until none is left.
    for _ in 0..40 {
        if lines.len() < 3 {
            return None;
        }
        let corners: Vec<Corner> = (0..lines.len())
            .map(|i| {
                let (a, b) = (lines[(i + lines.len() - 1) % lines.len()], lines[i]);
                let k = a.along.perp_dot(b.along);
                let at = if k.abs() < 0.03 {
                    b.start + b.along.perp() * a.width.max(b.width)
                } else {
                    let (p, q) = (
                        a.start + a.along.perp() * a.width,
                        b.start + b.along.perp() * b.width,
                    );
                    p + a.along * ((q - p).perp_dot(b.along) / k)
                };
                Corner {
                    at,
                    street: b.street,
                }
            })
            .collect();
        let worst = (0..lines.len())
            .map(|i| {
                let side = corners[(i + 1) % lines.len()].at - corners[i].at;
                (side.dot(lines[i].along), i)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        if worst.0 >= -0.01 {
            let outline: Vec<Vec2> = corners.iter().map(|corner| corner.at).collect();
            return (area(&outline) > 0.0).then_some(corners);
        }
        lines.remove(worst.1);
    }
    None
}
