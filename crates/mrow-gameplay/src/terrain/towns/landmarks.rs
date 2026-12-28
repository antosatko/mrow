//! The town buildings that are not houses, dressed with the kit: the church
//! and its tower, the fountain, market stalls, and walls along the quays.

use bevy::{math::Affine3A, prelude::*};

use super::{
    buildings::Form,
    canvas::{Dress, Surface},
    facades::{Facades, Wall},
    houses::Style,
    palette::{STONE, pick, tint},
};
use crate::terrain::SplitMix;

/// Awnings of the market's stalls.
const CANOPIES: [[f32; 3]; 5] = [
    [0.66, 0.15, 0.13],
    [0.16, 0.38, 0.26],
    [0.18, 0.31, 0.55],
    [0.82, 0.56, 0.14],
    [0.45, 0.22, 0.38],
];

impl Facades<'_> {
    pub(super) fn landmark(&mut self, style: Style, form: &Form, rng: &mut SplitMix) {
        let stone = (Surface::Ashlar, tint(STONE));
        let dress = Dress {
            wall: stone,
            roof: (Surface::Slate, tint([0.46, 0.49, 0.55])),
            plinth: (Surface::Ashlar, tint(STONE) * 0.8),
            trim: tint(STONE),
            frame: tint(STONE),
            accent: tint(pick(&CANOPIES, rng)),
            lit: false,
        };
        match style {
            Style::Church => self.nave(form, &dress),
            Style::Tower => self.tower(form, &dress),
            Style::Fountain => {
                let middle = (form.feet[0] + form.feet[2]) / 2.0;
                let place = Affine3A::from_translation(middle.with_y(form.ground));
                self.stamp_always("fountain", place, &dress);
            }
            Style::Stall => {
                let wall = Wall::new(form, 0);
                let mut place = wall.place(wall.length / 2.0, form.ground, Vec3::ONE);
                let deep = form.feet[1].distance(form.feet[2]);
                place.translation -= Vec3A::from(wall.out * (deep / 2.0));
                let name = pick(&["stall-0", "stall-1", "stall-2"], rng);
                self.stamp(name, place, &dress);
                // From afar the canopy is all there is to see.
                let canvas = (Surface::Paint, dress.accent.lerp(Vec3::splat(0.7), 0.5));
                let corner =
                    |x: f32, y: f32, back: f32| wall.at(x, form.ground + y) - wall.out * back;
                let wide = wall.length;
                self.far.face(
                    canvas,
                    &[
                        corner(-0.1, 2.2, -0.35),
                        corner(wide + 0.1, 2.2, -0.35),
                        corner(wide + 0.1, 2.7, deep),
                        corner(-0.1, 2.7, deep),
                    ],
                    wall.right,
                );
                let wood = (Surface::Paint, tint([0.36, 0.26, 0.17]));
                let front = [
                    corner(0.1, 0.0, 0.2),
                    corner(wide - 0.1, 0.0, 0.2),
                    corner(wide - 0.1, 0.95, 0.2),
                    corner(0.1, 0.95, 0.2),
                ];
                self.far.face(wood, &front, wall.right);
            }
            Style::Parapet => self.parapet(form, &dress),
            _ => {}
        }
    }

    fn stone_walls(&mut self, form: &Form, dress: &Dress) {
        for side in 0..4 {
            let wall = Wall::new(form, side);
            let low = form.feet[side].y;
            let face = [
                wall.at(0.0, low),
                wall.at(wall.length, low),
                wall.at(wall.length, form.eaves),
                wall.at(0.0, form.eaves),
            ];
            self.shell
                .shaded(dress.wall, &face, wall.right, &[0.7, 0.7, 1.0, 1.0]);
        }
    }

    fn nave(&mut self, form: &Form, dress: &Dress) {
        self.stone_walls(form, dress);
        if let Some([a, b]) = form.ridge {
            let first = usize::from(!form.along);
            for (side, peak) in [(first + 1, a), (first + 3, b)] {
                let wall = Wall::new(form, side % 4);
                let gable = [form.top(side + 1), form.top(side), peak];
                self.shell.face(dress.wall, &gable, wall.right);
            }
        }
        self.roof(form, dress, 0.35);
        let tall = form.eaves - form.ground;
        let scale = Vec3::new(1.25, tall * 0.62 / 5.0, 1.0);
        for side in [0, 2] {
            let wall = Wall::new(form, side);
            let count = (wall.length / 5.2).floor().max(1.0) as usize;
            let bay = wall.length / count as f32;
            for i in 0..=count {
                let x = (bay * i as f32).clamp(0.5, wall.length - 0.5);
                let foot = form.ground - 0.6;
                let height = Vec3::new(1.0, (tall * 0.85 + 0.6) / 9.6, 1.0);
                self.stamp_always("buttress", wall.place(x, foot, height), dress);
            }
            for i in 0..count {
                let x = bay * (i as f32 + 0.5);
                let y = form.ground + tall * 0.2;
                self.stamp("church-window", wall.place(x, y, scale), dress);
                self.pane(&wall, x, y, Vec2::new(1.5, tall * 0.55), dress);
            }
        }
        // A great window in the gable away from the tower.
        let wall = Wall::new(form, 1);
        let great = Vec3::new(2.2, tall * 0.85 / 5.0, 1.3);
        let place = wall.place(wall.length / 2.0, form.ground + tall * 0.22, great);
        self.stamp("church-window", place, dress);
    }

    fn tower(&mut self, form: &Form, dress: &Dress) {
        self.stone_walls(form, dress);
        self.roof(form, dress, 0.0);
        let foot = form.ground;
        for side in 0..4 {
            let wall = Wall::new(form, side);
            let middle = wall.length / 2.0;
            let size = (wall.length / 8.0).clamp(0.8, 1.3);
            let belfry = Vec3::new(1.4, 1.25, 1.0) * size;
            let y = form.eaves - 6.0 * size;
            for x in [middle - 1.35 * size, middle + 1.35 * size] {
                self.stamp("belfry", wall.place(x, y, belfry), dress);
                self.pane(&wall, x, y, Vec2::new(1.6, 4.2) * size, dress);
            }
            let clock = Vec3::new(1.5, 1.5, 1.0) * size;
            self.stamp_always("clock", wall.place(middle, y - 2.6 * size, clock), dress);
            for level in [foot + 9.0, y - 4.6 * size, form.eaves - 0.3] {
                let whole = Vec3::new(wall.length + 0.3, 2.0, 2.2);
                self.stamp_always("band", wall.place(middle, level, whole), dress);
            }
            for x in [0.5, wall.length - 0.5] {
                let tall = Vec3::new(1.1, (y - 5.0 * size - foot) / 9.6, 0.8);
                self.stamp_always("buttress", wall.place(x, foot - 0.6, tall), dress);
            }
            if side == 3 {
                self.stamp_always(
                    "church-door",
                    wall.place(middle, foot + 0.3, Vec3::ONE),
                    dress,
                );
            } else if side != 1 {
                let slit = Vec3::new(0.7, 0.8, 1.0);
                self.stamp(
                    "church-window",
                    wall.place(middle, foot + 11.0, slit),
                    dress,
                );
            }
        }
        if let Some([top, _]) = form.ridge {
            self.stamp_always("finial", Affine3A::from_translation(top), dress);
        }
    }

    /// A stone wall under a coping, a pier at its start.
    fn parapet(&mut self, form: &Form, dress: &Dress) {
        self.stone_walls(form, dress);
        let wall = Wall::new(form, 0);
        let deep = form.feet[1].distance(form.feet[2]);
        let middle = wall.at(wall.length / 2.0, form.eaves) - wall.out * (deep / 2.0);
        self.shell.block(
            (Surface::Ashlar, tint(STONE) * 1.05),
            middle,
            [
                wall.right * (wall.length / 2.0),
                wall.out * -(deep / 2.0 + 0.08),
                Vec3::Y * 0.1,
            ],
        );
        if wall.length > 5.0 {
            let mut place = wall.place(0.3, form.ground, Vec3::ONE);
            place.translation -= Vec3A::from(wall.out * (deep / 2.0));
            self.stamp_always("parapet-post", place, dress);
        }
    }
}
