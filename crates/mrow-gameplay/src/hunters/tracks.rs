//! The tank's running gear: its wheels rise and fall with the ground and
//! roll, and the links of each track are laid round them, moved on by as far
//! as that track has run. Measures are those of `tools/blender_hunters.py`.

use std::f32::consts::{PI, TAU};

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use super::{
    Look,
    tank::{Gun, Tank, Turret},
};

/// Places of the road wheels ahead of the middle, and their radius.
pub(super) const WHEELS: [f32; 5] = [1.86, 0.93, 0.0, -0.93, -1.86];
const WHEEL: f32 = 0.4;
/// The wheels at the ends of a track: ahead, up, and radius.
const IDLER: [f32; 3] = [2.6, 0.68, 0.24];
const SPROCKET: [f32; 3] = [-2.62, 0.66, 0.27];
/// How far a track's middle is off the tank's, and how thick a link is.
pub(super) const TRACK: f32 = 1.22;
const THICK: f32 = 0.05;
/// Length of a link. A few more or less than fit are stretched to close.
const PITCH: f32 = 0.172;
const LINKS: usize = 74;
/// How far the upper run hangs down.
const SAG: f32 = 0.07;
/// Past this from the camera (m) the running gear stands still.
const SEEN: f32 = 220.0;

/// A wheel of any kind, and how its model stands.
#[derive(Component)]
pub(super) struct Roller {
    tank: Entity,
    side: usize,
    /// Which road wheel it is, if it is one.
    road: Option<usize>,
    radius: f32,
    rest: Transform,
}

/// One link of a track.
#[derive(Component)]
pub(super) struct Shoe {
    tank: Entity,
    side: usize,
    index: usize,
}

/// Finds the moving parts of a tank's model, and makes its tracks from the
/// one link in it.
pub(super) fn fit(
    ready: On<WorldInstanceReady>,
    looks: Query<&ChildOf, With<Look>>,
    children: Query<&Children>,
    names: Query<(&Name, &Transform)>,
    meshes: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    mut commands: Commands,
) {
    let Ok(tank) = looks.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    for part in children.iter_descendants(ready.entity) {
        let Ok((name, &rest)) = names.get(part) else {
            continue;
        };
        let name = name.as_str();
        match name {
            "turret" => {
                commands.entity(part).insert(Turret(tank));
            }
            "guns" => {
                commands.entity(part).insert(Gun { tank, rest });
            }
            "link" => {
                for (mesh, material) in children
                    .iter_descendants(part)
                    .chain([part])
                    .filter_map(|found| meshes.get(found).ok())
                {
                    for shoe in 0..2 * LINKS {
                        commands.spawn((
                            Shoe {
                                tank,
                                side: shoe / LINKS,
                                index: shoe % LINKS,
                            },
                            mesh.clone(),
                            material.clone(),
                            Transform::default(),
                            ChildOf(tank),
                        ));
                    }
                }
                commands.entity(part).despawn();
            }
            _ => {
                let Some((kind, place)) = name.split_once('-') else {
                    continue;
                };
                let road = place.get(1..).and_then(|digit| digit.parse().ok());
                let radius = match (kind, road) {
                    ("wheel", Some(_)) => WHEEL,
                    ("idler", _) => IDLER[2],
                    ("sprocket", _) => SPROCKET[2],
                    _ => continue,
                };
                commands.entity(part).insert(Roller {
                    tank,
                    side: usize::from(place.starts_with('r')),
                    road,
                    radius,
                    rest,
                });
            }
        }
    }
}

/// Turns the wheels and lays the links of the tanks in sight.
pub(super) fn lay(
    cameras: Query<&GlobalTransform, With<crate::camera::GameplayCamera>>,
    tanks: Query<(Entity, &Tank, &GlobalTransform)>,
    mut rollers: Query<(&Roller, &mut Transform), Without<Shoe>>,
    mut shoes: Query<(&Shoe, &mut Transform), Without<Roller>>,
) {
    let Some(eye) = cameras.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    for (entity, tank, place) in &tanks {
        if place.translation().distance(eye) > SEEN {
            continue;
        }
        for (roller, mut place) in &mut rollers {
            if roller.tank != entity {
                continue;
            }
            let lift = roller.road.map_or(0.0, |i| tank.lift[roller.side][i]);
            let rolled = (tank.run[roller.side] / roller.radius) % TAU;
            place.translation = roller.rest.translation + Vec3::Y * lift;
            place.rotation = Quat::from_rotation_x(-rolled) * roller.rest.rotation;
        }
        let paths = [0, 1].map(|side| Path::round(&tank.lift[side]));
        for (shoe, mut place) in &mut shoes {
            if shoe.tank != entity {
                continue;
            }
            let path = &paths[shoe.side];
            let step = path.length / LINKS as f32;
            let on = (tank.run[shoe.side] / PITCH).rem_euclid(1.0);
            let along = (shoe.index as f32 + on) * step;
            let (a, b) = (path.at(along - step / 2.0), path.at(along + step / 2.0));
            let (at, way) = ((a + b) / 2.0, b - a);
            let x = if shoe.side == 0 { -TRACK } else { TRACK };
            place.translation = Vec3::new(x, at.y, -at.x);
            // Its horn points in, to the right of the way it runs.
            place.rotation = Quat::from_rotation_x(way.y.atan2(way.x)) * Quat::from_rotation_z(PI);
        }
    }
}

/// The closed line a track runs along, seen from the side as (ahead, up):
/// forward along the top, back along the ground.
struct Path {
    points: Vec<Vec2>,
    /// How far along the line each point is.
    marks: Vec<f32>,
    length: f32,
}

impl Path {
    fn round(lift: &[f32; 5]) -> Self {
        let circle = |[ahead, up, radius]: [f32; 3]| (Vec2::new(ahead, up), radius + THICK);
        let mut circles = vec![circle(SPROCKET), circle(IDLER)];
        circles.extend((WHEELS.iter().zip(lift)).map(|(ahead, lift)| {
            let up = WHEEL + THICK + lift;
            (Vec2::new(*ahead, up), WHEEL + THICK)
        }));
        // Which way out of each circle the belt to the next one leaves it.
        let count = circles.len();
        let leaves: Vec<Vec2> = (0..count)
            .map(|i| {
                let ((from, r0), (to, r1)) = (circles[i], circles[(i + 1) % count]);
                let along = to - from;
                let lean = ((r0 - r1) / along.length()).clamp(-1.0, 1.0);
                let along = along.normalize_or(Vec2::X);
                along * lean + along.perp() * (1.0 - lean * lean).sqrt()
            })
            .collect();
        let mut points = Vec::with_capacity(48);
        for (i, (middle, radius)) in circles.iter().enumerate() {
            let (comes, goes) = (leaves[(i + count - 1) % count], leaves[i]);
            // Clockwise round it; a wheel pushed up between two others only
            // touches the belt.
            let round = (comes.to_angle() - goes.to_angle()).rem_euclid(TAU);
            let round = if round > 1.2 * PI { 0.0 } else { round };
            let steps = (round / 0.3).ceil() as usize;
            for step in 0..=steps {
                let part = round * step as f32 / steps.max(1) as f32;
                let out = Vec2::from_angle(-part).rotate(comes);
                points.push(middle + out * radius);
            }
            if i == 0 {
                let from = middle + goes * radius;
                let to = circles[1].0 + goes * circles[1].1;
                points.extend((1..8).map(|k| {
                    let t = k as f32 / 8.0;
                    from.lerp(to, t) - Vec2::Y * SAG * 4.0 * t * (1.0 - t)
                }));
            }
        }
        points.push(points[0]);
        let mut length = 0.0;
        let mut marks = vec![0.0];
        for pair in points.windows(2) {
            length += pair[0].distance(pair[1]);
            marks.push(length);
        }
        Self {
            points,
            marks,
            length,
        }
    }

    fn at(&self, along: f32) -> Vec2 {
        let along = along.rem_euclid(self.length);
        let next = (self.marks.partition_point(|mark| *mark <= along)).min(self.marks.len() - 1);
        let (from, to) = (self.marks[next - 1], self.marks[next]);
        let part = (along - from) / (to - from).max(1.0e-4);
        self.points[next - 1].lerp(self.points[next], part)
    }
}
