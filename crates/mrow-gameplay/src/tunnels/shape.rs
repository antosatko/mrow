//! What a tunnel looks like: its rings of lining and road, how much of the
//! sky's light reaches them, the lamps, and the headwalls.

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::terrain::{
    HEADWALL, LINING, TUNNEL_CROWN, TUNNEL_HALF_WIDTH, TUNNEL_SPRING, Tunnel, vault,
};

/// Metres one tile of each texture covers.
const CONCRETE_TILE: f32 = 3.4;
const ASPHALT_TILE: f32 = 4.0;
const STONES_TILE: f32 = 3.6;
/// Distance between rings of the lining.
const RING: f32 = 2.0;
/// Faces around the vault, and lanes of faces across the road.
const FACES: usize = 18;
const LANES: usize = 10;
/// The road lies this much above the ground it meets at each end.
const LIFT: f32 = 0.02;
/// A kerb along each wall: height and width.
const KERB: (f32, f32) = (0.16, 0.45);
/// Distance between lamps along each wall, how high they hang, and their
/// length and height.
const LAMPS: f32 = 10.0;
const LAMP_HEIGHT: f32 = 3.9;
const LAMP: (f32, f32) = (1.3, 0.16);
/// How far the sky's light reaches in, and the least of it left inside.
const DAYLIGHT: f32 = 9.0;
const GLOOM: f32 = 0.05;
/// Thickness and height of the coping on a headwall.
const COPING: (f32, f32) = (0.18, 0.35);
/// Width of the arch framing a portal, and how far it stands out.
const ARCH: (f32, f32) = (0.75, 0.16);

/// Faces gathered into one mesh, in the chunk's frame.
#[derive(Default)]
pub(super) struct Sheet {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<Vec2>,
    /// The share of the sky's light that reaches each vertex, in U.
    skies: Vec<Vec2>,
    indices: Vec<u32>,
}

impl Sheet {
    fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, sky: f32) {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.skies.push(Vec2::new(sky, 0.5));
    }

    /// Joins the last two rows of `count` vertices each, facing the way of
    /// the vertices' normals.
    fn join(&mut self, count: usize) {
        let base = self.positions.len() - 2 * count;
        for i in 0..count - 1 {
            let [a, b, c, d] = [i, i + 1, i + count, i + count + 1].map(|v| base + v);
            self.face([a, b, c, d]);
        }
    }

    /// The square between corners `a`, `b`, `c`, `d`, listed in rows, if it
    /// has any width.
    fn face(&mut self, [a, b, c, d]: [usize; 4]) {
        let at = |i: usize| self.positions[i];
        if at(a) == at(b) && at(c) == at(d) {
            return;
        }
        let facing = (at(b) - at(a) + at(d) - at(c)).cross(at(c) - at(a) + at(d) - at(b));
        let order = if facing.dot(self.normals[a] + self.normals[d]) > 0.0 {
            [a, b, c, b, d, c]
        } else {
            [a, c, b, b, c, d]
        };
        self.indices.extend(order.map(|i| i as u32));
    }

    /// A flat square whose texture's axes run along `u` and `v`.
    fn flat(&mut self, corners: [Vec3; 4], normal: Vec3, [u, v]: [Vec3; 2], tile: f32) {
        let base = self.positions.len();
        for corner in corners {
            let uv = Vec2::new(corner.dot(u), -corner.dot(v)) / tile;
            self.vertex(corner, normal, uv, 1.0);
        }
        self.face([base, base + 1, base + 2, base + 3]);
    }

    /// A box in `frame`, `size` about `center`.
    fn block(&mut self, frame: &Frame, center: Vec3, size: Vec3, tile: f32) {
        let half = size / 2.0;
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let (u, v) = if u == 1 { (v, u) } else { (u, v) };
            for sign in [-1.0, 1.0] {
                let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(s, t)| {
                    let mut at = Vec3::ZERO;
                    at[axis] = sign * half[axis];
                    at[u] = s * half[u];
                    at[v] = t * half[v];
                    frame.point(center + at)
                });
                let axes = [u, v].map(|axis| frame.way(Vec3::AXES[axis]));
                self.flat(corners, frame.way(Vec3::AXES[axis] * sign), axes, tile);
            }
        }
    }

    /// The corners and triangles of several sheets as one.
    pub(super) fn triangles(sheets: &[&Self]) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
        for sheet in sheets {
            let base = vertices.len() as u32;
            vertices.extend_from_slice(&sheet.positions);
            let found = sheet.indices.as_chunks::<3>().0.iter();
            triangles.extend(found.map(|corners| corners.map(|i| i + base)));
        }
        (vertices, triangles)
    }

    pub(super) fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.skies)
        .with_inserted_indices(Indices::U32(self.indices));
        if let Err(error) = mesh.generate_tangents() {
            warn!("A tunnel has no tangents, so it looks flat: {error}");
        }
        mesh
    }
}

/// A cross-section of the road: X runs to its right, Y up, -Z along it.
#[derive(Clone, Copy)]
struct Frame {
    at: Vec3,
    right: Vec3,
    ahead: Vec3,
    /// Metres along the tunnel from its first portal.
    along: f32,
}

impl Frame {
    fn new(at: Vec3, ahead: Vec3, along: f32) -> Self {
        let ahead = ahead.normalize_or(Vec3::NEG_Z);
        let right = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
        Self {
            at,
            right,
            ahead,
            along,
        }
    }

    fn way(&self, local: Vec3) -> Vec3 {
        self.right * local.x + Vec3::Y * local.y - self.ahead * local.z
    }

    fn point(&self, local: Vec3) -> Vec3 {
        self.at + self.way(local)
    }
}

/// A tunnel's meshes, by material.
#[derive(Default)]
pub(super) struct Parts {
    pub lining: Sheet,
    pub road: Sheet,
    pub concrete: Sheet,
    pub stones: Sheet,
    pub lamps: Sheet,
    /// Where the light of each pair of lamps comes from.
    pub lights: Vec<Vec3>,
}

/// Builds `tunnel` around `origin`.
pub(super) fn parts(tunnel: &Tunnel, origin: Vec3) -> Parts {
    let mut parts = Parts::default();
    let line: Vec<Vec3> = tunnel.line.iter().map(|at| *at - origin).collect();
    let (frames, length) = frames(&line);
    let lamps = lamps(&frames, length);
    // The share of the open sky's light that reaches in.
    let sky = |along: f32| {
        let day = (-along.min(length - along).max(0.0) / DAYLIGHT).exp();
        GLOOM + (1.0 - GLOOM) * day
    };
    let section = section();
    for (index, frame) in frames.iter().enumerate() {
        let mut around = 0.0;
        for (i, (spot, normal)) in section.iter().enumerate() {
            if i > 0 {
                around += spot.distance(section[i - 1].0);
            }
            let at = frame.point(spot.extend(0.0));
            let normal = frame.way(normal.extend(0.0));
            let uv = Vec2::new(frame.along, around) / CONCRETE_TILE;
            parts.lining.vertex(at, normal, uv, sky(frame.along));
        }
        for lane in 0..=LANES {
            let across = (lane as f32 / LANES as f32 * 2.0 - 1.0) * TUNNEL_HALF_WIDTH;
            let at = frame.point(Vec3::new(across, LIFT, 0.0));
            let uv = Vec2::new(across, frame.along) / ASPHALT_TILE;
            parts.road.vertex(at, Vec3::Y, uv, sky(frame.along));
        }
        if index > 0 {
            parts.lining.join(section.len());
            parts.road.join(LANES + 1);
        }
    }
    for frame in &lamps {
        parts
            .lamps
            .block(frame, Vec3::ZERO, Vec3::new(0.1, LAMP.1, LAMP.0), 1.0);
    }
    parts.lights = lamps
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[a, b]| a.at.midpoint(b.at))
        .collect();
    if let ([first, second, ..], [.., before, last]) = (&line[..], &line[..]) {
        for (at, into, lip) in [
            (*first, *second - *first, tunnel.lips[0]),
            (*last, *before - *last, tunnel.lips[1]),
        ] {
            headwall(&mut parts, &Frame::new(at, into, 0.0), lip);
        }
    }
    parts
}

/// The rings along `line`, from a headwall's depth before its start to as
/// far past its end, and its length.
fn frames(line: &[Vec3]) -> (Vec<Frame>, f32) {
    let mut along = vec![0.0];
    for pair in line.windows(2) {
        along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
    }
    let length = along[along.len() - 1];
    let ways: Vec<Vec3> = line
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).normalize_or_zero())
        .collect();
    let steps = (length / RING).ceil().max(1.0) as usize;
    let spots = std::iter::once(-HEADWALL.0)
        .chain((0..=steps).map(|step| length * step as f32 / steps as f32))
        .chain([length + HEADWALL.0]);
    let last = ways.len() - 1;
    let frames = spots
        .map(|spot| {
            let i = along.partition_point(|at| *at <= spot).clamp(1, last + 1) - 1;
            let span = (along[i + 1] - along[i]).max(1e-3);
            let t = (spot - along[i]) / span;
            // Turned evenly from the middle of each stretch to the next's.
            let way = if t < 0.5 {
                ways[i.saturating_sub(1)].lerp(ways[i], (t + 0.5).max(0.0))
            } else {
                ways[i].lerp(ways[(i + 1).min(last)], (t - 0.5).min(1.0))
            };
            let way = if (0.0..=length).contains(&spot) {
                way
            } else {
                ways[i]
            };
            Frame::new(line[i] + ways[i] * (spot - along[i]), way, spot)
        })
        .collect();
    (frames, length)
}

/// The inside of the walls and vault, from the foot of the left wall over to
/// the right one, with the way each point faces.
fn section() -> Vec<(Vec2, Vec2)> {
    let rise = TUNNEL_CROWN - TUNNEL_SPRING;
    let (kerb, wide) = KERB;
    let wall = TUNNEL_HALF_WIDTH;
    let mut left = vec![
        (Vec2::new(-wall + wide, 0.0), Vec2::X),
        (Vec2::new(-wall + wide, kerb), Vec2::X),
        (Vec2::new(-wall + wide, kerb), Vec2::Y),
        (Vec2::new(-wall, kerb), Vec2::Y),
        (Vec2::new(-wall, kerb), Vec2::X),
        (Vec2::new(-wall, TUNNEL_SPRING * 0.5), Vec2::X),
    ];
    let right: Vec<_> = left
        .iter()
        .rev()
        .map(|(at, normal)| (at.with_x(-at.x), normal.with_x(-normal.x)))
        .collect();
    left.extend((0..=FACES).map(|i| {
        let (up, out) = (std::f32::consts::PI * i as f32 / FACES as f32).sin_cos();
        let at = Vec2::new(-out * wall, TUNNEL_SPRING + up * rise);
        (at, Vec2::new(out * rise, -up * wall).normalize())
    }));
    left.extend(right);
    left
}

/// The frame of each lamp: in pairs, one on each wall, evenly spaced.
fn lamps(frames: &[Frame], length: f32) -> Vec<Frame> {
    let count = (length / LAMPS).round().max(1.0) as usize;
    let mut lamps = Vec::new();
    for i in 0..count {
        let along = length * (i as f32 + 0.5) / count as f32;
        let next = frames
            .partition_point(|frame| frame.along <= along)
            .clamp(1, frames.len() - 1);
        let (a, b) = (frames[next - 1], frames[next]);
        let t = (along - a.along) / (b.along - a.along).max(1e-3);
        let frame = Frame::new(a.at.lerp(b.at, t), a.ahead.lerp(b.ahead, t), along);
        for side in [-1.0, 1.0] {
            // Where the vault is as high as the lamps hang.
            let up = (LAMP_HEIGHT - TUNNEL_SPRING) / (TUNNEL_CROWN - TUNNEL_SPRING);
            let across = TUNNEL_HALF_WIDTH * (1.0 - up * up).sqrt() - 0.12;
            let at = frame.point(Vec3::new(side * across, LAMP_HEIGHT, 0.0));
            lamps.push(Frame { at, ..frame });
        }
    }
    lamps
}

/// A stone wall across the road around the portal at `frame`, which looks
/// into the hill, up over the ground at `lip` behind it.
fn headwall(parts: &mut Parts, frame: &Frame, lip: f32) {
    let (deep, wide) = HEADWALL;
    let top = (lip - frame.at.y + 0.4).clamp(TUNNEL_CROWN + LINING + 0.9, 16.0);
    let foot = -1.5;
    let axes = [frame.right, Vec3::Y];
    // Columns of stone between the tube and the top.
    let mut columns = vec![-wide];
    columns.extend((0..=FACES * 2).map(|i| {
        -TUNNEL_HALF_WIDTH * (std::f32::consts::PI * i as f32 / (FACES * 2) as f32).cos()
    }));
    columns.push(wide);
    for (z, normal) in [(deep, -frame.ahead), (-deep, frame.ahead)] {
        for (i, pair) in columns.windows(2).enumerate() {
            let side = i == 0 || i == columns.len() - 2;
            let low = |x: f32| if side { foot } else { vault(x.abs()) };
            let corners = [
                Vec3::new(pair[0], low(pair[0]), z),
                Vec3::new(pair[1], low(pair[1]), z),
                Vec3::new(pair[0], top, z),
                Vec3::new(pair[1], top, z),
            ]
            .map(|at| frame.point(at));
            parts.stones.flat(corners, normal, axes, STONES_TILE);
        }
    }
    for side in [-1.0, 1.0] {
        let corners = [(foot, deep), (foot, -deep), (top, deep), (top, -deep)]
            .map(|(y, z)| frame.point(Vec3::new(side * wide, y, z)));
        let normal = frame.right * side;
        parts
            .stones
            .flat(corners, normal, [frame.ahead, Vec3::Y], STONES_TILE);
    }
    let corners = [(-wide, deep), (wide, deep), (-wide, -deep), (wide, -deep)]
        .map(|(x, z)| frame.point(Vec3::new(x, top, z)));
    parts
        .stones
        .flat(corners, Vec3::Y, [frame.right, frame.ahead], STONES_TILE);
    let over = COPING.0;
    parts.concrete.block(
        frame,
        Vec3::new(0.0, top + COPING.1 / 2.0, 0.0),
        Vec3::new((wide + over) * 2.0, COPING.1, (deep + over) * 2.0),
        CONCRETE_TILE,
    );
    arch(&mut parts.concrete, frame, deep);
}

/// A raised arch around the portal, on the face `deep` metres before it.
fn arch(concrete: &mut Sheet, frame: &Frame, deep: f32) {
    let (wide, out) = ARCH;
    // From the ground up one side, over, and down the other.
    let mut spots = vec![(Vec2::new(-TUNNEL_HALF_WIDTH, -0.5), Vec2::NEG_X)];
    spots.extend(
        section()
            .into_iter()
            .filter(|(at, _)| at.y >= TUNNEL_SPRING)
            .map(|(at, normal)| (at, -normal)),
    );
    spots.push((Vec2::new(TUNNEL_HALF_WIDTH, -0.5), Vec2::X));
    let mut along = 0.0;
    // The inner side, the face, and the outer side.
    let strips = [
        ((0.0, 0.0), (0.0, out)),
        ((0.0, out), (wide, out)),
        ((wide, out), (wide, 0.0)),
    ];
    for pair in spots.windows(2) {
        let next = along + pair[0].0.distance(pair[1].0);
        for (index, (from, to)) in strips.into_iter().enumerate() {
            let base = concrete.positions.len();
            for ((spot, outward), along) in [(pair[0], along), (pair[1], next)] {
                let normal = match index {
                    0 => frame.way((-outward).extend(0.0)),
                    1 => -frame.ahead,
                    _ => frame.way(outward.extend(0.0)),
                };
                for (off, z) in [from, to] {
                    let at = (spot + outward * off).extend(deep + z);
                    let uv = Vec2::new(off + z + index as f32 * 0.4, along) / CONCRETE_TILE;
                    concrete.vertex(frame.point(at), normal, uv, 1.0);
                }
            }
            concrete.face([base, base + 1, base + 2, base + 3]);
        }
        along = next;
    }
}
