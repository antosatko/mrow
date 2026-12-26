//! The running gear of the tracked hunters: their wheels rise and fall with
//! the ground and roll, and the links of each track are laid round them, moved
//! on by as far as that track has run.

use std::f32::consts::{PI, TAU};

use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use super::{
    Look,
    drive::Crawler,
    tank::{Gun, Turret},
};

/// The most road wheels a side can have.
pub(super) const MOST: usize = 6;

/// The measures of one kind of running gear, and how it drives.
pub(super) struct Gear {
    /// The road wheels' places ahead of the origin, from the front one back,
    /// and their radius.
    pub wheels: &'static [f32],
    wheel: f32,
    /// Radius of the rollers under a track's upper run.
    roller: f32,
    /// The wheels at the ends of a track: ahead, up, and radius.
    front: [f32; 3],
    rear: [f32; 3],
    /// Whether the front one is the sprocket.
    pulled: bool,
    /// How far a track's middle is off the hull's, and how thick a link is.
    pub track: f32,
    thick: f32,
    /// Length of a link. A few more or less than fit are stretched to close.
    pitch: f32,
    links: usize,
    /// How it gains speed (m/s²), and how fast it turns (radians/s).
    pub gain: f32,
    pub swing: f32,
    /// How far its road wheels rise and fall.
    pub travel: f32,
    /// What it runs trees down with.
    pub bulk: Vec3,
}

/// As in `tools/blender_t17.py`.
pub(super) static TANK: Gear = Gear {
    wheels: &[1.545, 0.391, -0.763, -1.917],
    wheel: 0.41,
    roller: 0.1,
    front: [2.313, 0.848, 0.275],
    rear: [-2.754, 0.665, 0.3],
    pulled: false,
    track: 1.07,
    thick: 0.06,
    pitch: 0.17,
    links: 74,
    gain: 3.0,
    swing: 0.6,
    travel: 0.16,
    bulk: Vec3::new(2.9, 1.4, 6.2),
};

/// As in `tools/blender_mu6.py`.
pub(super) static SPOTTER: Gear = Gear {
    wheels: &[1.085, 0.679, 0.288, -0.118, -0.509, -0.915],
    wheel: 0.15,
    roller: 0.075,
    front: [1.792, 0.623, 0.275],
    rear: [-1.574, 0.326, 0.175],
    pulled: true,
    track: 0.8,
    thick: 0.035,
    pitch: 0.1,
    links: 85,
    gain: 3.6,
    swing: 1.3,
    travel: 0.07,
    bulk: Vec3::new(2.1, 1.1, 4.1),
};

/// How far the upper run hangs down: onto its rollers.
const SAG: f32 = 0.02;
/// Past this from the camera (m) the running gear stands still.
const SEEN: f32 = 220.0;

/// A wheel of any kind, and how its model stands.
#[derive(Component)]
pub(super) struct Roller {
    of: Entity,
    side: usize,
    /// Which road wheel it is, if it is one.
    road: Option<usize>,
    radius: f32,
    rest: Transform,
}

/// One link of a track.
#[derive(Component)]
pub(super) struct Shoe {
    of: Entity,
    side: usize,
    index: usize,
}

/// Finds the moving parts of a model, and makes its tracks from the
/// one link in it.
pub(super) fn fit(
    ready: On<WorldInstanceReady>,
    looks: Query<&ChildOf, With<Look>>,
    crawlers: Query<&Crawler>,
    children: Query<&Children>,
    names: Query<(&Name, &Transform)>,
    meshes: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    mut commands: Commands,
) {
    let Ok(tank) = looks.get(ready.entity).map(ChildOf::parent) else {
        return;
    };
    let Ok(gear) = crawlers.get(tank).map(|crawler| crawler.gear) else {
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
                    for shoe in 0..2 * gear.links {
                        commands.spawn((
                            Shoe {
                                of: tank,
                                side: shoe / gear.links,
                                index: shoe % gear.links,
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
                let (road, radius) = match kind {
                    "wheel" => {
                        let place = place.get(1..).and_then(|digit| digit.parse().ok());
                        let Some(place) = place.filter(|place| *place < gear.wheels.len()) else {
                            continue;
                        };
                        (Some(place), gear.wheel)
                    }
                    "roller" => (None, gear.roller),
                    "idler" if gear.pulled => (None, gear.rear[2]),
                    "idler" => (None, gear.front[2]),
                    "sprocket" if gear.pulled => (None, gear.front[2]),
                    "sprocket" => (None, gear.rear[2]),
                    _ => continue,
                };
                commands.entity(part).insert(Roller {
                    of: tank,
                    side: usize::from(place.starts_with('r')),
                    road,
                    radius,
                    rest,
                });
            }
        }
    }
}

/// Turns the wheels and lays the links of those in sight.
pub(super) fn lay(
    cameras: Query<&GlobalTransform, With<crate::camera::GameplayCamera>>,
    crawlers: Query<(Entity, &Crawler, &GlobalTransform)>,
    mut rollers: Query<(&Roller, &mut Transform), Without<Shoe>>,
    mut shoes: Query<(&Shoe, &mut Transform), Without<Roller>>,
) {
    let Some(eye) = cameras.iter().next().map(GlobalTransform::translation) else {
        return;
    };
    for (entity, crawler, place) in &crawlers {
        if place.translation().distance(eye) > SEEN {
            continue;
        }
        let gear = crawler.gear;
        for (roller, mut place) in &mut rollers {
            if roller.of != entity {
                continue;
            }
            let lift = roller.road.map_or(0.0, |i| crawler.lift[roller.side][i]);
            let rolled = (crawler.run[roller.side] / roller.radius) % TAU;
            place.translation = roller.rest.translation + Vec3::Y * lift;
            place.rotation = Quat::from_rotation_x(-rolled) * roller.rest.rotation;
        }
        let paths = [0, 1].map(|side| Path::round(gear, &crawler.lift[side]));
        for (shoe, mut place) in &mut shoes {
            if shoe.of != entity {
                continue;
            }
            let path = &paths[shoe.side];
            let step = path.length / gear.links as f32;
            let on = (crawler.run[shoe.side] / gear.pitch).rem_euclid(1.0);
            let along = (shoe.index as f32 + on) * step;
            let (a, b) = (path.at(along - step / 2.0), path.at(along + step / 2.0));
            let (at, way) = ((a + b) / 2.0, b - a);
            let x = if shoe.side == 0 {
                -gear.track
            } else {
                gear.track
            };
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
    fn round(gear: &Gear, lift: &[f32; MOST]) -> Self {
        let circle = |[ahead, up, radius]: [f32; 3]| (Vec2::new(ahead, up), radius + gear.thick);
        let mut circles = vec![circle(gear.rear), circle(gear.front)];
        circles.extend((gear.wheels.iter().zip(lift)).map(|(ahead, lift)| {
            let radius = gear.wheel + gear.thick;
            (Vec2::new(*ahead, radius + lift), radius)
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
