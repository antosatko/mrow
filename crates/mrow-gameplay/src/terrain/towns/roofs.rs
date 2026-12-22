//! The roofs of houses: tiles, eaves and ridges, parapets, and the dormers,
//! chimneys and turrets that stand on them.

use bevy::{
    math::{Affine3A, Mat3A, Vec3A},
    prelude::*,
};

use super::{
    buildings::Form,
    canvas::{Dress, Finish, Surface},
    facades::{Facades, PARAPET, Wall},
    houses::{Building, Front},
    palette::{BRICK, STONE, pick, tint},
};
use crate::terrain::SplitMix;

/// How far a roof stands out over the walls.
pub(super) const EAVES: f32 = 0.45;

impl Facades<'_> {
    /// A pitched roof: tiles, the boards of its eaves, and its ridge. It
    /// stands out over the gables by `verge`.
    pub fn roof(&mut self, form: &Form, dress: &Dress, verge: f32) {
        let Some([a, b]) = form.ridge else {
            return;
        };
        let first = usize::from(!form.along);
        let wood = (Surface::Paint, tint([0.42, 0.33, 0.25]));
        let trim = (Surface::Paint, dress.trim * 0.8);
        let spire = a == b;
        let sides: &[usize] = if form.hipped || spire {
            &[0, 1, 2, 3]
        } else {
            &[0, 2]
        };
        for &i in sides {
            let side = (first + i) % 4;
            let wall = Wall::new(form, side);
            // The ridge over this wall, left to right as seen from outside.
            let (near, far) = match i {
                0 => (a, b),
                1 => (a, a),
                2 => (b, a),
                _ => (b, b),
            };
            let run = (near - wall.left).dot(-wall.out);
            let rise = near.y - form.eaves;
            let out = if spire { 0.3 } else { EAVES };
            let beside = if sides.len() == 4 { out } else { verge };
            let drop = out * rise / run.max(0.1);
            let lift = Vec3::Y * 0.12;
            let left = wall.at(-beside, form.eaves - drop) + wall.out * out;
            let right = wall.at(wall.length + beside, form.eaves - drop) + wall.out * out;
            let over = if sides.len() == 4 {
                Vec3::ZERO
            } else {
                wall.right * verge
            };
            let (near, far) = (near - over, far + over);
            let top = [left, right, far, near].map(|at| at + lift);
            let slope = if near == far { &top[..3] } else { &top[..] };
            self.shell.face(dress.roof, slope, wall.right);
            self.shell
                .face(wood, &[right, left, near, far], -wall.right);
            self.shell
                .face(trim, &[left, right, right + lift, left + lift], wall.right);
            if sides.len() == 2 {
                let boards = [
                    ([right, far, far + lift, right + lift], -wall.out),
                    ([near, left, left + lift, near + lift], wall.out),
                ];
                for (board, way) in boards {
                    self.shell.face(trim, &board, way);
                }
            }
            if sides.len() == 4 {
                // Tiles over the hip at this side's left.
                self.cap(left + lift, near + lift, dress.roof);
            }
        }
        if !spire {
            let along = (b - a).normalize_or_zero() * if form.hipped { 0.0 } else { verge };
            let lift = Vec3::Y * 0.12;
            self.cap(a - along + lift, b + along + lift, dress.roof);
        }
    }

    /// The rounded tiles along a ridge or hip.
    fn cap(&mut self, from: Vec3, to: Vec3, (surface, tint): Finish) {
        let along = (to - from).normalize_or(Vec3::X);
        let across = along.cross(Vec3::Y).normalize_or(Vec3::Z) * 0.17;
        let (low, high) = (Vec3::NEG_Y * 0.09, Vec3::Y * 0.09);
        let finish = (surface, tint * 0.9);
        self.shell.face(
            finish,
            &[
                from + across + low,
                to + across + low,
                to + high,
                from + high,
            ],
            along,
        );
        self.shell.face(
            finish,
            &[
                to - across + low,
                from - across + low,
                from + high,
                to + high,
            ],
            -along,
        );
    }

    /// A flat roof behind the parapet the walls end in.
    pub fn flat_roof(&mut self, form: &Form, dress: &Dress) {
        let felt = (Surface::Plaster, tint([0.36, 0.35, 0.34]));
        let top = [form.top(3), form.top(2), form.top(1), form.top(0)];
        self.shell.face(felt, &top, Vec3::X);
        let coping = (Surface::Ashlar, tint(STONE));
        for side in 0..4 {
            let wall = Wall::new(form, side);
            let middle = wall.at(wall.length / 2.0, form.eaves + PARAPET) - wall.out * 0.12;
            self.shell.block(
                coping,
                middle,
                [
                    wall.right * (wall.length / 2.0),
                    wall.out * -0.2,
                    Vec3::Y * 0.08,
                ],
            );
            let back = wall.panel(
                (wall.length, 0.0),
                (form.eaves, form.eaves + PARAPET),
                -0.25,
            );
            self.shell.face(dress.wall, &back, -wall.right);
        }
    }

    /// Dormers, chimneys, and what stands on a flat roof.
    pub fn roof_dressing(
        &mut self,
        building: &Building,
        form: &Form,
        dress: &Dress,
        rng: &mut SplitMix,
    ) {
        let size = building.size();
        let Some([a, b]) = form.ridge else {
            let middle = (form.top(0) + form.top(2)) / 2.0;
            let wall = Wall::new(form, 0);
            if size.x > 9.0 && building.front != Front::Hall {
                let mut place = wall.place(0.0, 0.0, Vec3::ONE);
                place.translation = middle.into();
                self.stamp_always("roof-kit", place, dress);
            }
            return;
        };
        let steep = building.pitch;
        if form.along && !form.hipped && size.y > 8.5 && steep > 0.6 && rng.unit() < 0.6 {
            for side in [0, 2] {
                let wall = Wall::new(form, side);
                let count = (wall.length / 3.6).floor().clamp(1.0, 4.0) as usize;
                for i in 0..count {
                    let x = wall.length * (i as f32 + 0.5) / count as f32;
                    let mut place = wall.place(x, form.eaves + steep * 0.9 + 0.12, Vec3::ONE);
                    place.translation -= Vec3A::from(wall.out * 0.9);
                    self.stamp_always("dormer", place, dress);
                }
            }
        }
        let brick = Dress {
            wall: (Surface::Brick, tint(pick(&BRICK, rng))),
            ..*dress
        };
        let count = if a.distance(b) > 9.0 { 2 } else { 1 };
        for i in 0..count {
            let share = if count == 2 {
                0.14 + 0.72 * i as f32
            } else {
                0.2 + 0.6 * rng.unit()
            };
            let out = (b - a).with_y(0.0).normalize_or(Vec3::X);
            let place = Affine3A::from_mat3_translation(
                Mat3::from_cols(out.cross(Vec3::Y), Vec3::Y, -out),
                a.lerp(b, share) - Vec3::Y * 1.2,
            );
            self.stamp_always("chimney", place, &brick);
        }
    }

    /// The clock turret over a town hall.
    pub fn turret(&mut self, form: &Form, dress: &Dress) {
        let middle = form.ridge.map_or_else(
            || (form.top(0) + form.top(2)) / 2.0 + Vec3::Y * 0.8,
            |[a, b]| a.midpoint(b) - Vec3::Y * 0.6,
        );
        let wall = Wall::new(form, 0);
        for turn in 0..4 {
            let spin = Mat3A::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2);
            let mut place = wall.place(0.0, 0.0, Vec3::ONE);
            place.matrix3 = spin * place.matrix3;
            let out = place.matrix3.z_axis;
            if turn == 0 {
                place.translation = middle.into();
                self.stamp_always("lantern-turret", place, dress);
            }
            place.translation = Vec3A::from(middle) + out * 1.2 + Vec3A::Y * 1.55;
            place.matrix3 *= 0.85;
            self.stamp_always("clock", place, dress);
        }
    }
}
