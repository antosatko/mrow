//! The buildings of a town as geometry: those on one chunk become a
//! single vertex-coloured mesh and a single collider, so a whole town costs
//! little to draw and to stream.

use avian3d::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    Town,
    houses::{Building, Style},
};
use crate::terrain::{CHUNK_SIZE, ChunkCoord, SplitMix};

/// How far walls reach below the lowest ground under them, in metres.
const FOOTING: f32 = 0.8;
const STOREY: f32 = 2.9;
/// How far windows and doors stand proud of their wall.
const PROUD: f32 = 0.05;

const PLASTER: [[f32; 3]; 8] = [
    [0.87, 0.82, 0.72],
    [0.90, 0.87, 0.80],
    [0.84, 0.70, 0.50],
    [0.80, 0.62, 0.48],
    [0.76, 0.52, 0.42],
    [0.82, 0.77, 0.66],
    [0.72, 0.74, 0.70],
    [0.88, 0.76, 0.58],
];
const TILES: [[f32; 3]; 5] = [
    [0.58, 0.28, 0.19],
    [0.52, 0.24, 0.17],
    [0.62, 0.34, 0.23],
    [0.47, 0.25, 0.20],
    [0.55, 0.31, 0.24],
];
const SLATE: [f32; 3] = [0.27, 0.28, 0.31];
const STONE: [f32; 3] = [0.66, 0.63, 0.57];
const PLINTH: [f32; 3] = [0.46, 0.44, 0.41];
const GLASS: [f32; 3] = [0.13, 0.17, 0.21];
const FRAME: [f32; 3] = [0.90, 0.89, 0.85];
const DOORS: [[f32; 3]; 4] = [
    [0.36, 0.23, 0.14],
    [0.18, 0.30, 0.25],
    [0.42, 0.15, 0.12],
    [0.20, 0.27, 0.38],
];
const SHUTTERS: [[f32; 3]; 3] = [[0.25, 0.38, 0.32], [0.33, 0.42, 0.50], [0.42, 0.27, 0.17]];
const WATER: [f32; 3] = [0.20, 0.36, 0.42];
const WOOD: [f32; 3] = [0.45, 0.33, 0.22];
/// Canopies of stalls and awnings over shops, striped with `CANVAS`.
const AWNINGS: [[f32; 3]; 5] = [
    [0.62, 0.16, 0.14],
    [0.18, 0.36, 0.26],
    [0.20, 0.30, 0.52],
    [0.78, 0.55, 0.16],
    [0.42, 0.22, 0.36],
];
const CANVAS: [f32; 3] = [0.90, 0.87, 0.78];

/// The buildings on one chunk, relative to its centre.
pub(in crate::terrain) struct TownChunk {
    pub mesh: Mesh,
    pub collider: Collider,
}

pub(in crate::terrain) fn town_chunk(town: &Town, coord: ChunkCoord) -> Option<TownChunk> {
    let middle = coord.center();
    let half = Vec2::splat(CHUNK_SIZE / 2.0);
    let offset = town.site.center - middle;
    let mut paint = Painter::default();
    let mut hulls = Vec::new();
    for building in town.buildings_in(middle - half, middle + half) {
        let grounds = building
            .corners
            .map(|at| town.ground(at + town.site.center));
        let low = grounds.iter().copied().fold(f32::INFINITY, f32::min) - FOOTING;
        let high = grounds.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let form = Form::new(building, offset, low, high);
        let key = (building.center() * 64.0).as_ivec2();
        let mut rng = SplitMix::new(town.site.seed as u32, key);
        paint.building(building, &form, &mut rng);
        hulls.extend(Collider::convex_hull(&form.hull()));
    }
    if hulls.is_empty() {
        return None;
    }
    let collider = Collider::compound(
        hulls
            .into_iter()
            .map(|hull| (Vec3::ZERO, Quat::IDENTITY, hull))
            .collect(),
    );
    Some(TownChunk {
        mesh: paint.mesh(),
        collider,
    })
}

/// A building's shape: four walls, and a roof whose ridge may shrink to a
/// point.
struct Form {
    /// The corners, wall `i` running from `i` to the next, its inside on
    /// the `perp()` side.
    feet: [Vec3; 4],
    /// Height of the highest ground at the walls, and of the eaves.
    ground: f32,
    eaves: f32,
    /// The ridge's ends, each over the wall before it: over wall 1 and
    /// wall 3, or for a ridge across the street over wall 0 and wall 2.
    ridge: Option<[Vec3; 2]>,
    /// Whether the ridge runs along the street.
    along: bool,
}

impl Form {
    fn new(building: &Building, offset: Vec2, low: f32, high: f32) -> Self {
        let feet = building.corners.map(|at| (at + offset).extend(low).xzy());
        let eaves = high + building.height;
        let size = building.size();
        let along = building.style == Style::OldTown || size.x >= size.y;
        let span = if along { size.y } else { size.x };
        let ridge = (building.pitch > 0.0).then(|| {
            let top = eaves + building.pitch * span / 2.0;
            let over = |a: usize, b: usize| ((feet[a] + feet[b]) / 2.0).with_y(top);
            let ends = if along {
                [over(1, 2), over(3, 0)]
            } else {
                [over(2, 3), over(0, 1)]
            };
            if building.style == Style::Tower {
                [(ends[0] + ends[1]) / 2.0; 2]
            } else {
                ends
            }
        });
        Self {
            feet,
            ground: high,
            eaves,
            ridge,
            along,
        }
    }

    fn top(&self, corner: usize) -> Vec3 {
        self.feet[corner % 4].with_y(self.eaves)
    }

    fn hull(&self) -> Vec<Vec3> {
        let mut points: Vec<Vec3> = self.feet.to_vec();
        points.extend((0..4).map(|i| self.top(i)));
        match self.ridge {
            Some([a, b]) if a != b => points.extend([a, b]),
            Some([a, _]) => points.push(a),
            None => {}
        }
        points
    }
}

/// What dresses one wall of a house.
#[derive(Clone, Copy)]
struct Look {
    shutters: Option<[f32; 3]>,
    door: Option<[f32; 3]>,
    /// The awning's colour, where the ground floor is a shop.
    shop: Option<[f32; 3]>,
    /// The colour of the bands along each floor, if it has them.
    band: Option<[f32; 3]>,
}

#[derive(Default)]
struct Painter {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

fn pick<const N: usize>(colors: &[[f32; 3]; N], rng: &mut SplitMix) -> [f32; 3] {
    colors[(rng.unit() * N as f32) as usize % N]
}

impl Painter {
    /// A flat face, its corners counter-clockwise from outside.
    fn face(&mut self, corners: &[Vec3], [r, g, b]: [f32; 3]) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or(Vec3::Y);
        let color = Color::srgb(r, g, b).to_linear().to_f32_array();
        let first = self.positions.len() as u32;
        for corner in corners {
            self.positions.push(corner.to_array());
            self.normals.push(normal.to_array());
            self.colors.push(color);
        }
        for i in 1..corners.len() as u32 - 1 {
            self.indices.extend([first, first + i, first + i + 1]);
        }
    }

    fn building(&mut self, building: &Building, form: &Form, rng: &mut SplitMix) {
        let style = building.style;
        match style {
            Style::Fountain => return self.fountain(form),
            Style::Stall => return self.stall(form, rng),
            Style::Parapet => return self.parapet(form),
            _ => {}
        }
        let wall = match style {
            Style::Church | Style::Tower => STONE,
            _ => {
                let shade = 0.92 + 0.12 * rng.unit();
                pick(&PLASTER, rng).map(|channel| (channel * shade).min(1.0))
            }
        };
        let roof = match style {
            Style::Church | Style::Tower => SLATE,
            Style::Inner if rng.unit() < 0.4 => SLATE,
            _ => pick(&TILES, rng),
        };
        let plinth = form.ground + 0.5;
        for i in 0..4 {
            let (a, b) = (form.feet[i], form.feet[(i + 1) % 4]);
            self.face(&[b, a, a.with_y(plinth), b.with_y(plinth)], PLINTH);
            self.face(
                &[
                    b.with_y(plinth),
                    a.with_y(plinth),
                    form.top(i),
                    form.top(i + 1),
                ],
                wall,
            );
        }
        self.roof(form, style, wall, roof, None);
        match style {
            Style::Church | Style::Tower => {
                for i in 0..4 {
                    self.tall_windows(form, i, style);
                }
            }
            _ => {
                let shutters =
                    (style != Style::Inner && rng.unit() < 0.55).then(|| pick(&SHUTTERS, rng));
                let door = pick(&DOORS, rng);
                let shop = building.shop.then(|| pick(&AWNINGS, rng));
                // A band of darker plaster along each floor of taller houses.
                let banded = style == Style::Inner || form.eaves - form.ground > 3.5 * STOREY;
                let band = banded.then(|| wall.map(|channel| channel * 0.82));
                for i in 0..4 {
                    // A row's houses stand wall to wall.
                    if i % 2 == 1 && style != Style::Suburb {
                        continue;
                    }
                    let front = i == 0;
                    let look = Look {
                        shutters,
                        door: front.then_some(door),
                        shop: shop.filter(|_| front),
                        band,
                    };
                    self.windows(form, i, &look);
                }
                if let Some(ridge) = form.ridge {
                    self.chimney(ridge, rng);
                }
            }
        }
    }

    /// A round basin with a smaller bowl on a column in its middle.
    fn fountain(&mut self, form: &Form) {
        let middle = (form.feet[0] + form.feet[2]) / 2.0;
        let radius = form.feet[0].distance(form.feet[1]) / 2.0;
        let rim = form.eaves;
        self.basin(middle, radius, rim);
        self.basin(middle.with_y(rim - 0.2), 0.22, rim + 1.2);
        self.basin(middle.with_y(rim + 0.9), radius * 0.42, rim + 1.3);
    }

    /// A round wall from `foot` up to `rim`, with water inside it.
    fn basin(&mut self, foot: Vec3, radius: f32, rim: f32) {
        const SIDES: usize = 12;
        let ring = |radius: f32, y: f32| {
            let corner = move |i: usize| {
                let (sin, cos) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                foot.with_y(y) + Vec3::new(cos, 0.0, -sin) * radius
            };
            std::array::from_fn::<Vec3, SIDES, _>(corner)
        };
        let (low, high) = (ring(radius, foot.y), ring(radius, rim));
        let (inner, water) = (ring(radius * 0.85, rim), ring(radius * 0.85, rim - 0.1));
        for i in 0..SIDES {
            let j = (i + 1) % SIDES;
            self.face(&[low[i], low[j], high[j], high[i]], STONE);
            self.face(&[high[i], high[j], inner[j], inner[i]], STONE);
        }
        self.face(&water, WATER);
    }

    /// The roof; with `stripes` its slopes alternate between `roof` and
    /// that colour, as a canopy's do.
    fn roof(
        &mut self,
        form: &Form,
        style: Style,
        wall: [f32; 3],
        roof: [f32; 3],
        stripes: Option<[f32; 3]>,
    ) {
        let Some([a, b]) = form.ridge else {
            let top = [form.top(3), form.top(2), form.top(1), form.top(0)];
            self.face(&top, [0.42, 0.41, 0.40]);
            return;
        };
        // Walls 0 and 2 carry the eaves of a ridge along the street, walls
        // 1 and 3 its gables; across it they change places.
        let first = usize::from(!form.along);
        let overhang = match style {
            Style::OldTown | Style::Inner => 0.0,
            _ => 0.35,
        };
        let ridge = (a - b).normalize_or_zero();
        let (a, b) = (a + ridge * overhang, b - ridge * overhang);
        for (side, [near, far]) in [(first, [b, a]), (first + 2, [a, b])] {
            let (left, right) = (form.top(side), form.top(side + 1));
            let along = (right - left).normalize_or_zero();
            // Down the slope, past the wall.
            let down = ((left + right) - (near + far)) / 2.0;
            let eave = down.normalize_or_zero() * 0.5;
            let (left, right) = (
                left + eave - along * overhang,
                right + eave + along * overhang,
            );
            match stripes {
                None => self.face(&[right, left, near, far], roof),
                Some(other) => {
                    const STRIPES: usize = 6;
                    for k in 0..STRIPES {
                        let (t0, t1) = (k as f32 / STRIPES as f32, (k + 1) as f32 / STRIPES as f32);
                        let color = if k % 2 == 0 { roof } else { other };
                        let corners = [
                            right.lerp(left, t0),
                            right.lerp(left, t1),
                            far.lerp(near, t1),
                            far.lerp(near, t0),
                        ];
                        self.face(&corners, color);
                    }
                }
            }
        }
        if a == b {
            // A spire: four slopes rather than two and their gables.
            for side in [first + 1, first + 3] {
                self.face(&[form.top(side + 1), form.top(side), a], roof);
            }
            return;
        }
        let (a, b) = (a - ridge * overhang, b + ridge * overhang);
        for (side, peak) in [(first + 1, a), (first + 3, b)] {
            self.face(&[form.top(side + 1), form.top(side), peak], wall);
        }
    }

    /// A rectangle on wall `i`: its middle's distance along the wall from
    /// the corner, its foot's height, its size, and how far it stands out.
    fn panel(&mut self, form: &Form, i: usize, at: Vec2, size: Vec2, out: f32, color: [f32; 3]) {
        let (a, b) = (form.feet[i], form.feet[(i + 1) % 4]);
        let along = (b - a).with_y(0.0).normalize_or(Vec3::X);
        let outward = along.cross(Vec3::NEG_Y) * out;
        let foot = a.with_y(at.y) + along * at.x + outward;
        let (half, up) = (along * size.x / 2.0, Vec3::Y * size.y);
        self.face(
            &[foot + half, foot - half, foot - half + up, foot + half + up],
            color,
        );
    }

    fn windows(&mut self, form: &Form, i: usize, look: &Look) {
        let Look {
            shutters,
            door,
            shop,
            band,
        } = *look;
        let length = form.feet[i].distance(form.feet[(i + 1) % 4]);
        let columns = ((length - 1.2) / 2.7).floor().max(1.0) as usize;
        let storeys = ((form.eaves - form.ground) / STOREY).round().max(1.0) as usize;
        let storey = (form.eaves - form.ground) / storeys as f32;
        let window = Vec2::new(1.0, 1.35);
        if let Some(band) = band {
            for floor in 1..storeys {
                let at = Vec2::new(length / 2.0, form.ground + storey * floor as f32 - 0.12);
                self.panel(form, i, at, Vec2::new(length, 0.22), PROUD * 0.6, band);
            }
        }
        for floor in 0..storeys {
            if let Some(awning) = shop.filter(|_| floor == 0 && storeys > 1) {
                self.shopfront(form, i, length, storey, door.unwrap_or(DOORS[0]), awning);
                continue;
            }
            for column in 0..columns {
                let along = length * (column as f32 + 0.5) / columns as f32;
                let foot = form.ground + storey * floor as f32;
                if let Some(door) = door.filter(|_| floor == 0 && column == columns / 2) {
                    let size = Vec2::new(1.15, 2.2);
                    // Down to the street, where the ground falls away.
                    let sill = Vec2::new(along, foot - 0.3);
                    self.panel(form, i, sill, size + Vec2::new(0.3, 0.45), PROUD, FRAME);
                    self.panel(form, i, sill, size + Vec2::Y * 0.3, PROUD * 2.0, door);
                    continue;
                }
                let sill = Vec2::new(along, foot + storey * 0.32);
                let frame = window + 0.24;
                self.panel(form, i, sill - Vec2::Y * 0.12, frame, PROUD, FRAME);
                self.panel(form, i, sill, window, PROUD * 2.0, GLASS);
                if let Some(color) = shutters {
                    for side in [-0.86, 0.86] {
                        let at = sill + Vec2::X * side;
                        self.panel(form, i, at, Vec2::new(0.45, 1.4), PROUD * 1.6, color);
                    }
                }
            }
        }
    }

    /// A ground floor given over to a shop: a wide window either side of
    /// its door, under a striped awning that leans out over the pavement.
    fn shopfront(
        &mut self,
        form: &Form,
        i: usize,
        length: f32,
        storey: f32,
        door: [f32; 3],
        awning: [f32; 3],
    ) {
        let foot = form.ground;
        let middle = length / 2.0;
        let door_size = Vec2::new(1.2, 2.3);
        self.panel(
            form,
            i,
            Vec2::new(middle, foot - 0.3),
            door_size + Vec2::new(0.3, 0.45),
            PROUD,
            FRAME,
        );
        self.panel(
            form,
            i,
            Vec2::new(middle, foot - 0.3),
            door_size + Vec2::Y * 0.3,
            PROUD * 2.0,
            door,
        );
        let pane = (middle - 1.4).min(4.2);
        if pane > 0.8 {
            for side in [-1.0, 1.0] {
                let at = Vec2::new(middle + side * (0.95 + pane / 2.0), foot + 0.45);
                self.panel(
                    form,
                    i,
                    at - Vec2::Y * 0.1,
                    Vec2::new(pane + 0.24, 2.05),
                    PROUD,
                    door,
                );
                self.panel(form, i, at, Vec2::new(pane, 1.85), PROUD * 2.0, GLASS);
            }
        }
        // The awning, from just under the first floor out and down.
        let (a, b) = (form.feet[i], form.feet[(i + 1) % 4]);
        let along = (b - a).with_y(0.0).normalize_or(Vec3::X);
        let outward = along.cross(Vec3::NEG_Y);
        let width = (pane * 2.0 + 2.4).min(length - 0.4);
        let top = foot + storey * 0.93;
        let start = a.with_y(top) + along * (middle - width / 2.0) + outward * PROUD;
        let (high, low) = (start, start + outward * 1.5 - Vec3::Y * 0.55);
        const STRIPES: usize = 8;
        for k in 0..STRIPES {
            let (t0, t1) = (k as f32 / STRIPES as f32, (k + 1) as f32 / STRIPES as f32);
            let color = if k % 2 == 0 { awning } else { CANVAS };
            let (s0, s1) = (along * width * t0, along * width * t1);
            self.face(&[low + s0, low + s1, high + s1, high + s0], color);
            // Seen from below too.
            self.face(&[high + s0, high + s1, low + s1, low + s0], color);
        }
    }

    /// A stall: a wooden counter, four posts, and a striped canopy.
    fn stall(&mut self, form: &Form, rng: &mut SplitMix) {
        let counter = form.ground + 0.95;
        for i in 0..4 {
            let (a, b) = (form.feet[i], form.feet[(i + 1) % 4]);
            self.face(&[b, a, a.with_y(counter), b.with_y(counter)], WOOD);
        }
        let top = [3, 2, 1, 0].map(|i| form.feet[i].with_y(counter));
        self.face(&top, [0.55, 0.42, 0.28]);
        let middle = (form.feet[0] + form.feet[2]) / 2.0;
        for corner in form.feet {
            let inward = (middle - corner).with_y(0.0).normalize_or_zero() * 0.12;
            let foot = corner + inward;
            let (u, v) = (Vec3::X * 0.05, Vec3::Z * 0.05);
            let ring = [foot - u - v, foot + u - v, foot + u + v, foot - u + v];
            for k in 0..4 {
                let (p, q) = (ring[k], ring[(k + 1) % 4]);
                self.face(&[p, q, q.with_y(form.eaves), p.with_y(form.eaves)], WOOD);
            }
        }
        let canopy = pick(&AWNINGS, rng);
        self.roof(form, Style::Stall, canopy, canopy, Some(CANVAS));
    }

    /// A plain stone wall with a flat coping.
    fn parapet(&mut self, form: &Form) {
        for i in 0..4 {
            let (a, b) = (form.feet[i], form.feet[(i + 1) % 4]);
            self.face(&[b, a, form.top(i), form.top(i + 1)], STONE);
        }
        let top = [form.top(3), form.top(2), form.top(1), form.top(0)];
        self.face(&top, [0.58, 0.56, 0.52]);
    }

    /// A church's windows, and the openings of its belfry.
    fn tall_windows(&mut self, form: &Form, i: usize, style: Style) {
        let length = form.feet[i].distance(form.feet[(i + 1) % 4]);
        if style == Style::Tower {
            let sill = Vec2::new(length / 2.0, form.eaves - 5.0);
            self.panel(form, i, sill, Vec2::new(length * 0.3, 3.4), PROUD, GLASS);
            return;
        }
        let columns = (length / 5.0).floor().max(1.0) as usize;
        let height = (form.eaves - form.ground) * 0.55;
        for column in 0..columns {
            let along = length * (column as f32 + 0.5) / columns as f32;
            let sill = Vec2::new(along, form.ground + height * 0.45);
            self.panel(form, i, sill, Vec2::new(1.5, height), PROUD, GLASS);
        }
    }

    fn chimney(&mut self, [a, b]: [Vec3; 2], rng: &mut SplitMix) {
        let along = (b - a).with_y(0.0).normalize_or(Vec3::X) * 0.45;
        let across = along.cross(Vec3::Y) * 0.8;
        let foot = a.lerp(b, 0.2 + 0.6 * rng.unit()) - Vec3::Y * 1.2;
        let up = Vec3::Y * 2.3;
        let ring = [
            foot - along - across,
            foot - along + across,
            foot + along + across,
            foot + along - across,
        ];
        // Whichever way round the ring runs, faces look away from its axis.
        for i in 0..4 {
            let (a, b) = (ring[i], ring[(i + 1) % 4]);
            let outside = (b - a).cross(up).dot((a + b) / 2.0 - foot) > 0.0;
            let (a, b) = if outside { (a, b) } else { (b, a) };
            self.face(&[a, b, b + up, a + up], PLINTH);
        }
        let mut top = ring.map(|at| at + up);
        if (top[1] - top[0]).cross(top[2] - top[0]).y < 0.0 {
            top.reverse();
        }
        self.face(&top, GLASS);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
