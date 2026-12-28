//! Dresses the buildings of a chunk with the town kit: walls and roofs in
//! their materials, then windows, doors and shopfronts laid out by storey.
//! `roofs.rs` puts the roofs on; `landmarks.rs` holds the buildings that are not houses.

use bevy::{math::Affine3A, prelude::*};

use super::{
    buildings::{Form, Layer, STOREY},
    canvas::{Canvas, Dress, Surface},
    houses::{Building, Front, Style, Trade},
    kit::Kit,
    palette::{BEAMS, dress, pick, tint},
    roofs::EAVES,
};
use crate::terrain::SplitMix;

const DARK_GLASS: [f32; 3] = [1.0, 1.0, 1.0];

/// The share of windows that are lit by night.
const LIT: f32 = 0.45;

/// Height of a shop's ground floor, sign and all.
const SHOPFRONT: f32 = 3.75;
/// Rise of a flat roof's parapet.
pub(super) const PARAPET: f32 = 0.7;

/// One wall as seen from outside: `x` runs to the right from its left end,
/// `y` is a height.
#[derive(Clone, Copy)]
pub(super) struct Wall {
    pub left: Vec3,
    pub right: Vec3,
    pub out: Vec3,
    pub length: f32,
}

impl Wall {
    pub fn new(form: &Form, side: usize) -> Self {
        let (a, b) = (form.feet[side], form.feet[(side + 1) % 4]);
        let along = (b - a).with_y(0.0).normalize_or(Vec3::X);
        Self {
            left: b,
            right: -along,
            out: along.cross(Vec3::NEG_Y),
            length: a.distance(b),
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Vec3 {
        self.left.with_y(y) + self.right * x
    }

    pub fn place(&self, x: f32, y: f32, scale: Vec3) -> Affine3A {
        let turn = Mat3::from_cols(self.right * scale.x, Vec3::Y * scale.y, self.out * scale.z);
        Affine3A::from_mat3_translation(turn, self.at(x, y))
    }

    /// The corners of a rectangle standing `out` from the wall.
    pub fn panel(&self, x: (f32, f32), y: (f32, f32), out: f32) -> [Vec3; 4] {
        [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]
            .map(|(x, y)| self.at(x, y) + self.out * out)
    }
}

/// How a house's floors and windows are laid out.
struct Plan {
    /// Height its front door is at.
    step: f32,
    /// Heights of the floors over the ground floor, and of the eaves.
    floors: Vec<f32>,
    storey: f32,
    window: &'static str,
    /// French windows on some of the upper floors.
    balconies: bool,
    flowers: bool,
}

fn glazing(dress: &Dress) -> Surface {
    if dress.lit {
        Surface::Lit
    } else {
        Surface::Glass
    }
}

pub(super) struct Facades<'a> {
    pub kit: &'a Kit,
    pub shell: Canvas,
    pub near: Canvas,
    pub far: Canvas,
}

impl<'a> Facades<'a> {
    pub fn new(kit: &'a Kit) -> Self {
        Self {
            kit,
            shell: Canvas::default(),
            near: Canvas::default(),
            far: Canvas::default(),
        }
    }

    pub fn meshes(self) -> Vec<(Layer, Mesh)> {
        (self.shell.meshes().map(|(s, mesh)| (Layer::Shell(s), mesh)))
            .chain(self.near.meshes().map(|(s, mesh)| (Layer::Near(s), mesh)))
            .chain(self.far.meshes().map(|(s, mesh)| (Layer::Far(s), mesh)))
            .collect()
    }

    /// A kit part drawn up close only.
    pub fn stamp(&mut self, name: &str, place: Affine3A, dress: &Dress) {
        if let Some(part) = self.kit.part(name) {
            self.near.stamp(part, place, dress);
        }
    }

    /// A kit part drawn at every distance.
    pub fn stamp_always(&mut self, name: &str, place: Affine3A, dress: &Dress) {
        if let Some(part) = self.kit.part(name) {
            self.shell.stamp(part, place, dress);
        }
    }

    /// Builds one building, its front door `step` high, `open` telling
    /// whether a side stands clear of its neighbours.
    pub fn building(
        &mut self,
        building: &Building,
        form: &Form,
        step: f32,
        open: &dyn Fn(usize) -> bool,
        rng: &mut SplitMix,
    ) {
        match building.style {
            Style::OldTown | Style::Inner | Style::Suburb => {
                self.house(building, form, step, open, rng);
            }
            _ => self.landmark(building.style, form, rng),
        }
    }

    fn house(
        &mut self,
        building: &Building,
        form: &Form,
        step: f32,
        open: &dyn Fn(usize) -> bool,
        rng: &mut SplitMix,
    ) {
        let style = building.style;
        let (dress, timbered) = dress(style, building.front, rng);
        let shop = building.front.is_shop();
        let ground = if shop { SHOPFRONT } else { STOREY };
        let upper = (form.eaves - step - ground).max(0.0);
        let count = (upper / STOREY).round() as usize;
        let storey = if count > 0 {
            upper / count as f32
        } else {
            STOREY
        };
        let window = match style {
            _ if timbered => "window-plain",
            Style::Inner => pick(&["window-framed", "window-arched", "window-framed"], rng),
            _ => pick(
                &[
                    "window-shutters",
                    "window-shutters",
                    "window-plain",
                    "window-framed",
                    "window-arched",
                ],
                rng,
            ),
        };
        let plan = Plan {
            step,
            floors: (0..=count)
                .map(|i| step + ground + storey * i as f32)
                .collect(),
            storey,
            window,
            balconies: style == Style::Inner && rng.unit() < 0.6,
            flowers: !timbered && rng.unit() < 0.3,
        };
        self.walls(form, &dress);
        if form.ridge.is_some() {
            self.roof(
                form,
                &dress,
                if style == Style::Suburb { EAVES } else { 0.0 },
            );
        } else {
            self.flat_roof(form, &dress);
        }
        for side in 0..4 {
            let front = side == 0;
            if !open(side) && !front {
                continue;
            }
            let wall = Wall::new(form, side);
            if timbered {
                self.timbers(&wall, &plan, side % 2 == 1);
            }
            // The ends of a terrace have few windows, the gardens plain ones.
            let spacing = match side {
                0 => 2.6,
                2 => 3.2,
                _ => 5.0,
            };
            self.windows(&wall, &plan, &dress, building.front, front, spacing, rng);
            if front && style != Style::Suburb {
                self.front_trim(&wall, form, &plan, &dress, style, rng);
            }
        }
        self.roof_dressing(building, form, &dress, rng);
        if building.front == Front::Hall {
            self.turret(form, &dress);
        }
    }

    /// Four walls on a stone plinth, and the gables over them.
    fn walls(&mut self, form: &Form, dress: &Dress) {
        let plinth = form.ground + 0.45;
        let top = match form.ridge {
            Some(_) => form.eaves,
            None => form.eaves + PARAPET,
        };
        for side in 0..4 {
            let wall = Wall::new(form, side);
            let across = (0.0, wall.length);
            let low = form.feet[side].y;
            let foot = wall.panel(across, (low, plinth), 0.0);
            self.shell
                .shaded(dress.plinth, &foot, wall.right, &[0.6, 0.6, 1.0, 1.0]);
            let face = wall.panel(across, (plinth, top), 0.0);
            self.shell
                .shaded(dress.wall, &face, wall.right, &[0.84, 0.84, 1.0, 1.0]);
        }
        if let Some([a, b]) = form.ridge
            && !form.hipped
        {
            let first = usize::from(!form.along);
            for (side, peak) in [(first + 1, a), (first + 3, b)] {
                let wall = Wall::new(form, side % 4);
                self.shell.face(
                    dress.wall,
                    &[form.top(side + 1), form.top(side), peak],
                    wall.right,
                );
            }
        }
    }

    /// Dark oak beams: a post between windows, a sill and a head to every
    /// floor, braces at the ends.
    fn timbers(&mut self, wall: &Wall, plan: &Plan, gable: bool) {
        let wood = (Surface::Paint, tint(BEAMS));
        let mut beam = |from: Vec3, to: Vec3, wide: f32| {
            let along = (to - from) / 2.0;
            let side = wall.out.cross(along.normalize_or(Vec3::Y)) * (wide / 2.0);
            let middle = from.midpoint(to) + wall.out * 0.02;
            self.shell
                .block(wood, middle, [along, side, wall.out * 0.035]);
        };
        let columns = ((wall.length - 1.2) / 2.6).floor().max(1.0);
        for (i, &floor) in plan.floors.iter().enumerate() {
            beam(wall.at(0.0, floor), wall.at(wall.length, floor), 0.24);
            let Some(&next) = plan.floors.get(i + 1) else {
                continue;
            };
            if !gable {
                let rail = floor + plan.storey * 0.3 - 0.12;
                beam(wall.at(0.1, rail), wall.at(wall.length - 0.1, rail), 0.14);
            }
            let bay = wall.length / columns;
            for column in 0..=columns as usize {
                let x = (bay * column as f32).clamp(0.1, wall.length - 0.1);
                beam(wall.at(x, floor), wall.at(x, next), 0.2);
            }
            let lean = (bay * 0.24).min(0.8);
            for (from, to) in [(0.15, lean), (wall.length - 0.15, wall.length - lean)] {
                beam(wall.at(to, floor), wall.at(from, next), 0.16);
            }
        }
    }

    fn windows(
        &mut self,
        wall: &Wall,
        plan: &Plan,
        dress: &Dress,
        front: Front,
        is_front: bool,
        spacing: f32,
        rng: &mut SplitMix,
    ) {
        let columns = ((wall.length - 1.2) / spacing).floor().max(1.0) as usize;
        if wall.length < 3.0 {
            return;
        }
        let bay = wall.length / columns as f32;
        let window = if is_front {
            plan.window
        } else {
            "window-plain"
        };
        let shop = is_front && front.is_shop();
        if shop {
            self.shopfront(wall, plan, dress, front, rng);
        }
        // Shutters need more room than a narrow bay has.
        let window = if window == "window-shutters" && bay < 2.45 {
            "window-framed"
        } else {
            window
        };
        for column in 0..columns {
            let x = bay * (column as f32 + 0.5);
            if !shop {
                if is_front && column == columns / 2 {
                    let suburb = wall.length < 15.0 && plan.floors.len() <= 2;
                    self.door(wall, x, plan.step, dress, suburb);
                } else {
                    self.window(wall, x, plan.step, plan.storey.max(2.6), window, dress);
                }
            }
            for (i, pair) in plan.floors.windows(2).enumerate() {
                let french = is_front
                    && plan.balconies
                    && columns > 1
                    && (column + i) % 2 == 0
                    && i + 2 < plan.floors.len();
                if french {
                    let place = wall.place(x, pair[0] + 0.12, Vec3::ONE);
                    self.stamp("window-balcony", place, dress);
                    self.pane(wall, x, pair[0] + 0.12, Vec2::new(1.15, 2.1), dress);
                    continue;
                }
                self.window(wall, x, pair[0], pair[1] - pair[0], window, dress);
                if is_front && plan.flowers && pair[1] - pair[0] > 2.3 && rng.unit() < 0.5 {
                    let sill = pair[0] + (pair[1] - pair[0]) * 0.32;
                    self.stamp("flower-box", wall.place(x, sill, Vec3::ONE), dress);
                }
            }
        }
    }

    fn window(&mut self, wall: &Wall, x: f32, floor: f32, storey: f32, name: &str, dress: &Dress) {
        let at = wall.at(x, floor);
        let chance = (at.dot(Vec3::new(12.99, 78.23, 37.72)).sin() * 4375.85).rem_euclid(1.0);
        let dress = &Dress {
            lit: chance < LIT,
            ..*dress
        };
        // Under low eaves, small plain ones that clear the roof.
        let low = storey < 2.3;
        let (name, scale, sill) = if low {
            let scale = ((storey * 0.75 - 0.3) / 1.45).clamp(0.3, 0.9);
            ("window-plain", scale, floor + storey * 0.2)
        } else {
            let scale = (storey / STOREY).clamp(0.75, 1.15);
            (name, scale, floor + storey * 0.32)
        };
        self.stamp(name, wall.place(x, sill, Vec3::new(1.0, scale, 1.0)), dress);
        self.pane(wall, x, sill, Vec2::new(1.0, 1.45 * scale), dress);
        if name == "window-shutters" {
            let wood = (Surface::Paint, dress.accent);
            for side in [-0.86, 0.86] {
                let across = (x + side - 0.23, x + side + 0.23);
                let face = wall.panel(across, (sill, sill + 1.45 * scale), 0.05);
                self.far.face(wood, &face, wall.right);
            }
        }
    }

    /// A window as seen from afar: a frame and a dark pane.
    pub fn pane(&mut self, wall: &Wall, x: f32, y: f32, size: Vec2, dress: &Dress) {
        let half = size.x / 2.0;
        let edge = 0.12;
        let frame = wall.panel(
            (x - half - edge, x + half + edge),
            (y - edge, y + size.y + edge),
            0.04,
        );
        self.far
            .face((Surface::Paint, dress.trim), &frame, wall.right);
        let glass = wall.panel((x - half, x + half), (y, y + size.y), 0.1);
        self.far
            .face((glazing(dress), tint(DARK_GLASS)), &glass, wall.right);
    }

    fn door(&mut self, wall: &Wall, x: f32, step: f32, dress: &Dress, porch: bool) {
        let name = if porch { "door-porch" } else { "door" };
        let scale = if porch {
            Vec3::ONE
        } else {
            Vec3::new(1.0, 0.94, 1.0)
        };
        self.stamp(name, wall.place(x, step + 0.12, scale), dress);
        let far = wall.panel((x - 0.65, x + 0.65), (step - 0.2, step + 2.4), 0.06);
        self.far
            .face((Surface::Paint, dress.accent), &far, wall.right);
    }

    /// A ground floor of shop windows between pilasters, its sign hanging
    /// over the street.
    fn shopfront(
        &mut self,
        wall: &Wall,
        plan: &Plan,
        dress: &Dress,
        front: Front,
        rng: &mut SplitMix,
    ) {
        let height = (plan.floors[0] - plan.step) / SHOPFRONT;
        let step = plan.step + 0.05;
        let ends = 0.45;
        let (door, bays, wide, bay): (f32, usize, f32, Option<&str>) = match front {
            Front::Trade(Trade::Garage) => {
                let room = wall.length - 2.0 * ends - 1.4;
                let count = (room / 3.3).floor().clamp(1.0, 2.0);
                (1.4, count as usize, room / count, Some("garage-door"))
            }
            _ => {
                let room = wall.length - 2.0 * ends - 1.4;
                let count = (room / 2.0).round().max(1.0);
                (1.4, count as usize, room / count, None)
            }
        };
        if wide < 0.8 {
            return;
        }
        let far = |canvas: &mut Canvas, x: (f32, f32), y: (f32, f32), out, finish| {
            canvas.face(finish, &wall.panel(x, y, out), wall.right);
        };
        let paint = (Surface::Paint, dress.accent);
        let top = step + 3.6 * height;
        far(
            &mut self.far,
            (0.15, wall.length - 0.15),
            (step - 0.3, top),
            0.12,
            paint,
        );
        let awnings = bay.is_none() && (rng.unit() < 0.65 || front != Front::Shop);
        let canvas = (Surface::Paint, dress.accent.lerp(Vec3::splat(0.7), 0.5));
        let mut x = ends;
        for i in 0..=bays {
            if i == bays.div_ceil(2) {
                let place = wall.place(x + door / 2.0, step, Vec3::new(1.0, height, 1.0));
                self.stamp("shop-door", place, dress);
                x += door;
            }
            if i == bays {
                break;
            }
            let middle = x + wide / 2.0;
            match bay {
                Some(name) => {
                    let scale = Vec3::new((wide / 3.2).min(1.15), height, 1.0);
                    self.stamp(name, wall.place(middle, step, scale), dress);
                    let (from, to) = (middle - wide * 0.42, middle + wide * 0.42);
                    let dark = (Surface::Paint, Vec3::splat(0.03));
                    far(
                        &mut self.far,
                        (from, to),
                        (step, step + 2.6 * height),
                        0.2,
                        dark,
                    );
                }
                None => {
                    let scale = Vec3::new(wide / 2.0, height, 1.0);
                    let name = pick(&["shop-bay-0", "shop-bay-1"], rng);
                    let dress = &Dress {
                        lit: true,
                        ..*dress
                    };
                    self.stamp(name, wall.place(middle, step, scale), dress);
                    let glass = (Surface::Lit, Vec3::ONE);
                    let (from, to) = (x + 0.12, x + wide - 0.12);
                    let y = (step + 0.72 * height, step + 2.5 * height);
                    far(&mut self.far, (from, to), y, 0.2, glass);
                    if awnings {
                        self.stamp("awning", wall.place(middle, step, scale), dress);
                        let high = wall.at(x, step + 3.0 * height) + wall.out * 0.3;
                        let low = wall.at(x, step + 2.35 * height) + wall.out * 1.5;
                        let across = wall.right * wide;
                        self.far.face(
                            canvas,
                            &[low, low + across, high + across, high],
                            wall.right,
                        );
                    }
                }
            }
            x += wide;
        }
        for x in [0.28, wall.length - 0.28] {
            self.stamp(
                "shop-pilaster",
                wall.place(x, step, Vec3::new(1.0, height, 1.0)),
                dress,
            );
        }
        let stretch = Vec3::new(wall.length - 0.2, height, 1.0);
        self.stamp(
            "shop-fascia",
            wall.place(wall.length / 2.0, step, stretch),
            dress,
        );
        let sign = match front {
            Front::Trade(Trade::Gunsmith) => "sign-gunsmith",
            Front::Trade(Trade::Outfitter) => "sign-outfitter",
            Front::Trade(Trade::Garage) => "sign-garage",
            _ if rng.unit() < 0.55 => pick(
                &[
                    "sign-cup",
                    "sign-book",
                    "sign-key",
                    "sign-fish",
                    "sign-pretzel",
                ],
                rng,
            ),
            _ => return,
        };
        let trade = matches!(front, Front::Trade(_));
        let place = wall.place(
            0.55,
            plan.floors[0] + if trade { 1.5 } else { 0.7 },
            Vec3::ONE,
        );
        if trade {
            // Worth seeing from down the street.
            self.stamp_always(sign, place, dress);
        } else {
            self.stamp(sign, place, dress);
        }
    }

    /// Bands along the floors, corner stones, a cornice or gutter.
    fn front_trim(
        &mut self,
        wall: &Wall,
        form: &Form,
        plan: &Plan,
        dress: &Dress,
        style: Style,
        rng: &mut SplitMix,
    ) {
        let middle = wall.length / 2.0;
        let whole = Vec3::new(wall.length, 1.0, 1.0);
        let first = plan.floors[0];
        if style == Style::Inner {
            let trim = (Surface::Paint, dress.trim);
            for &floor in &plan.floors[..plan.floors.len() - 1] {
                self.stamp("band", wall.place(middle, floor, whole), dress);
                let face = wall.panel((0.0, wall.length), (floor - 0.08, floor + 0.12), 0.05);
                self.far.face(trim, &face, wall.right);
            }
            let top = match form.ridge {
                Some(_) => form.eaves - 0.35,
                None => form.eaves + PARAPET - 0.05,
            };
            let count = wall.length.round().max(1.0);
            for i in 0..count as usize {
                let x = wall.length * (i as f32 + 0.5) / count;
                let scale = Vec3::new(wall.length / count, 1.0, 1.0);
                self.stamp("cornice", wall.place(x, top, scale), dress);
            }
            let face = wall.panel((0.0, wall.length), (top - 0.3, top), 0.2);
            self.far.face(trim, &face, wall.right);
            let stones = ((form.eaves - first) / 1.2).floor() as usize;
            for i in 0..stones {
                let y = first + 0.1 + i as f32 * 1.2;
                self.stamp("quoins", wall.place(0.0, y, Vec3::ONE), dress);
                // Mirrored at the other corner by a turn, which keeps its
                // faces outward.
                let mut place = wall.place(wall.length, y, Vec3::ONE);
                place.matrix3 =
                    Mat3A::from_cols((-wall.right).into(), Vec3A::Y, (-wall.out).into());
                self.stamp("quoins", place, dress);
            }
        }
        if form.ridge.is_some() && form.along {
            let y = form.eaves - EAVES * 0.85 + 0.08;
            let mut place = wall.place(middle, y, whole);
            place.translation += Vec3A::from(wall.out * (EAVES + 0.07));
            self.stamp("gutter", place, dress);
            let foot = if first - plan.step > 3.3 {
                first
            } else {
                plan.step - 0.3
            };
            let tall = form.eaves - 0.3 - foot;
            let x = if rng.unit() < 0.5 {
                0.14
            } else {
                wall.length - 0.14
            };
            self.stamp(
                "downpipe",
                wall.place(x, foot, Vec3::new(1.0, tall, 1.0)),
                dress,
            );
        }
    }
}
