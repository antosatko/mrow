//! The boat on the stern of President Masaryk. A `RaftOrder` sends it out
//! with a machine gun, a mine or nothing aboard: it is swung over the stern
//! and makes for the player. The gun circles and shoots; the mine is laid as
//! near as the water lets it, and the boat comes home. Models and measures
//! are those of `tools/blender_raft.py`.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};

use super::{
    Smoothing,
    hitboxes::{self, End, Shape, ShipPart},
    mounts::{MachineGun, Turntable},
};
use crate::{
    audio::{Sfx, SoundCue},
    car::Car,
    layers::GameLayer,
    particles::{self, Burst as _},
    terrain::{Terrain, WATER_LEVEL},
    weapons::SeaMine,
};

/// Where it rests on the ship, and where it is put on the water, with its
/// bow to the stern in both; the lift between, and how long that takes.
const STOWED: Vec3 = Vec3::new(1.54, 1.4, 22.05);
const ASTERN: Vec3 = Vec3::new(1.54, 0.0, 27.8);
const LIFT: f32 = 0.9;
const SWING: f32 = 8.0;
/// Where fittings stand on it, and how deep a mine floats.
const BOW: Vec3 = Vec3::new(0.0, 0.15, -1.45);
const STERN: Vec3 = Vec3::new(0.0, 0.15, 1.95);
const MINE_DEPTH: f32 = -0.4;
const MUZZLE: [Vec3; 1] = [Vec3::new(0.0, 0.0, -0.95)];
/// Its speed (m/s), how fast it gains it (m/s²), and turns (radians/s).
const SPEED: f32 = 7.0;
const GAIN: f32 = 1.6;
const TURN: f32 = 0.7;
/// How far ahead it looks, how deep water must be, and seconds between
/// looks.
const AHEAD: f32 = 12.0;
const DEEP: f32 = 0.6;
const LOOK: f32 = 0.2;
/// How fast and for how many seconds it backs away from an obstacle, and the
/// room its hull needs.
const BACK: f32 = 1.5;
const BACKING: f32 = 2.0;
const ROOM: Vec3 = Vec3::new(1.5, 0.5, 5.8);
/// How far off the player it keeps: with a gun, and with nothing aboard.
const CIRCLE: f32 = 32.0;
const VISIT: f32 = 14.0;
/// How far its gun shoots, and how near a mine is brought.
const REACH: f32 = 110.0;
const LAY: f32 = 7.0;
/// Seconds without coming nearer after which a mine is laid anyway.
const STUCK: f32 = 10.0;
/// It comes home when the player is farther off than this.
const LOST: f32 = 600.0;

/// What it can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fitting {
    MachineGun,
    Mine,
}

/// Sends a raft out, or calls it home.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct RaftOrder {
    /// Whose, by the entity with its `Ship`; `None` for the nearest one.
    pub ship: Option<Entity>,
    pub task: RaftTask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RaftTask {
    Out(Option<Fitting>),
    Home,
}

/// The boat. Its place is in the frame of its ship, with the water at 0.
#[derive(Component)]
pub(crate) struct Raft {
    ship: Entity,
    state: State,
    fitting: Option<Fitting>,
    /// The fitting's look and shape.
    fitted: Vec<Entity>,
    shapes: Vec<Entity>,
    /// What it is sent out with once it is home.
    next: Option<Option<Fitting>>,
    /// Where it is on the water (x and z), its heading, and its speed.
    at: Vec2,
    heading: f32,
    speed: f32,
    /// The heading it steers, and seconds until it looks again.
    course: f32,
    look: f32,
    /// How near it came to the player, and for how long no nearer.
    nearest: f32,
    stuck: f32,
    /// Whether it is swung out with its bow away from the ship; it is taken
    /// up as it comes, from where it lay.
    turned: bool,
    lifted: Transform,
    /// Seconds it still backs away from what it ran up to, and the way round
    /// the player it goes, 1 or -1.
    backing: f32,
    round: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Stowed,
    /// Over the stern: how far out, 0 to 1, and whether it goes out.
    Swinging(f32, bool),
    Out,
    Home,
}

/// Puts a raft on the ship with this hull and look.
pub(super) fn stow(commands: &mut Commands, server: &AssetServer, hull: Entity, ship: Entity) {
    let raft = commands
        .spawn((
            Name::new("Raft"),
            Transform::from_translation(STOWED),
            Visibility::default(),
            RigidBody::Kinematic,
            ChildOf(hull),
        ))
        .id();
    let shapes = [
        (
            ShipPart::Raft,
            Vec3::new(0.0, 0.1, -0.15),
            Shape::Box(Vec3::new(1.26, 0.8, 5.7)),
        ),
        (
            ShipPart::Engine,
            Vec3::new(0.0, 0.35, 0.75),
            Shape::Box(Vec3::new(0.56, 0.5, 0.76)),
        ),
    ]
    .map(|(part, middle, shape)| hitboxes::add(commands, raft, part, middle, shape));
    commands.entity(raft).insert(Raft {
        ship,
        state: State::Stowed,
        fitting: None,
        fitted: Vec::new(),
        shapes: shapes.to_vec(),
        next: None,
        at: Vec2::ZERO,
        heading: 0.0,
        speed: 0.0,
        course: 0.0,
        look: 0.0,
        nearest: f32::MAX,
        stuck: 0.0,
        turned: true,
        lifted: Transform::IDENTITY,
        backing: 0.0,
        round: 1.0,
    });
    model(commands, server, raft, "ships/raft.glb", Vec3::ZERO);
}

fn model(
    commands: &mut Commands,
    server: &AssetServer,
    parent: Entity,
    file: &'static str,
    at: Vec3,
) -> Entity {
    commands
        .spawn((
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(file))),
            Transform::from_translation(at),
            ChildOf(parent),
        ))
        .observe(fit_out)
        .id()
}

fn fit_out(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    names: Query<&Name>,
    looks: Query<&MeshMaterial3d<StandardMaterial>>,
    materials: Res<Assets<StandardMaterial>>,
    mut smoothing: ResMut<Smoothing>,
    mut commands: Commands,
) {
    for part in children.iter_descendants(ready.entity) {
        if let Ok(look) = looks.get(part)
            && let Some(material) = materials.get(&look.0)
        {
            smoothing.want(look.0.id(), material);
        }
        match names.get(part).map(Name::as_str) {
            Ok("raft-mg") => {
                let table = Turntable::new(ready.entity, 0.0);
                commands.entity(part).insert(table);
            }
            Ok("raft-gun") => {
                commands.entity(part).insert(MachineGun::new(&MUZZLE));
            }
            _ => {}
        }
    }
}

impl Raft {
    fn fit(
        &mut self,
        commands: &mut Commands,
        server: &AssetServer,
        body: Entity,
        fitting: Option<Fitting>,
    ) {
        self.strip(commands);
        self.fitting = fitting;
        let (file, at, part, up, shape) = match fitting {
            None => return,
            Some(Fitting::MachineGun) => (
                "ships/raft-gun.glb",
                BOW,
                ShipPart::MachineGun(End::Fore),
                0.55,
                Shape::Drum(0.4, 1.1),
            ),
            Some(Fitting::Mine) => (
                "ships/mine.glb",
                STERN,
                ShipPart::Mine,
                0.38,
                Shape::Drum(0.26, 0.76),
            ),
        };
        self.fitted = vec![
            model(commands, server, body, file, at),
            hitboxes::add(commands, body, part, at + Vec3::Y * up, shape),
        ];
    }

    fn strip(&mut self, commands: &mut Commands) {
        self.fitting = None;
        for entity in self.fitted.drain(..) {
            commands.entity(entity).despawn();
        }
    }

    /// What it can run into: all that is solid but itself.
    fn obstacles(&self) -> SpatialQueryFilter {
        SpatialQueryFilter::from_mask(GameLayer::Ground)
            .with_excluded_entities(self.shapes.iter().chain(&self.fitted).copied())
    }

    /// Whether its hull has room at `at` with this heading.
    fn fits(&self, at: Vec2, angle: f32, frame: &GlobalTransform, spatial: &SpatialQuery) -> bool {
        let middle = frame.transform_point(Vec3::new(at.x, 0.4, at.y));
        let turn = frame.rotation() * Quat::from_rotation_y(angle);
        let room = Collider::cuboid(ROOM.x, ROOM.y, ROOM.z);
        (spatial.shape_intersections(&room, middle, turn, &self.obstacles())).is_empty()
    }

    /// The clear heading nearest to the one toward `goal`, both in the
    /// frame of the ship, whose place in the world is `frame`.
    fn steer(
        &self,
        goal: Vec2,
        frame: &GlobalTransform,
        spatial: &SpatialQuery,
        terrain: &Terrain,
    ) -> Option<f32> {
        let to = goal - self.at;
        let straight = (-to.x).atan2(-to.y);
        let ahead = AHEAD.min(to.length());
        let filter = self.obstacles();
        let from = frame.transform_point(Vec3::new(self.at.x, 0.35, self.at.y));
        [0.0, 0.4, 0.8, 1.2, 1.7, 2.3]
            .into_iter()
            .flat_map(|off| {
                // First to the side it already heads for.
                let side = if wrapped(self.heading - straight) < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                [straight + off * side, straight - off * side]
            })
            .find(|&course| {
                let way = frame.rotation() * heading(course);
                let sides = way.cross(Vec3::Y) * 1.1;
                let deep = [0.35, 0.7, 1.0].into_iter().all(|share| {
                    let at = from + way * ahead * share;
                    terrain.height.height(at.x, at.z) < WATER_LEVEL - DEEP
                });
                let Ok(way) = Dir3::new(way) else {
                    return false;
                };
                deep && [-1.0, 1.0].into_iter().all(|side| {
                    spatial
                        .cast_ray(from + sides * side, way, ahead + 1.0, true, &filter)
                        .is_none()
                })
            })
    }
}

fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The way a heading points, as -Z turned left by it.
fn heading(angle: f32) -> Vec3 {
    Quat::from_rotation_y(angle) * Vec3::NEG_Z
}

pub(super) fn order(
    mut orders: MessageReader<RaftOrder>,
    car: Query<&GlobalTransform, With<Car>>,
    mut rafts: Query<(&mut Raft, &GlobalTransform)>,
) {
    for order in orders.read() {
        let near = car
            .single()
            .map_or(Vec3::ZERO, GlobalTransform::translation);
        let raft = (rafts.iter_mut())
            .filter(|(raft, _)| order.ship.is_none_or(|ship| raft.ship == ship))
            .min_by(|(_, a), (_, b)| {
                let away = |place: &GlobalTransform| place.translation().distance(near);
                away(a).total_cmp(&away(b))
            });
        let Some((mut raft, _)) = raft else {
            continue;
        };
        raft.next = match order.task {
            RaftTask::Out(fitting) => Some(fitting),
            RaftTask::Home => None,
        };
        // One already out changes its fitting aboard the ship.
        match raft.state {
            State::Out => raft.state = State::Home,
            State::Swinging(share, true) => raft.state = State::Swinging(share, false),
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sail(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    server: Res<AssetServer>,
    spatial: SpatialQuery,
    terrain: Res<Terrain>,
    car: Query<&Transform, (With<Car>, Without<Raft>)>,
    ships: Query<&Transform, (Without<Raft>, Without<Car>)>,
    frames: Query<&GlobalTransform>,
    mut rafts: Query<(Entity, &mut Raft, &mut Transform, &ChildOf)>,
    children: Query<&Children>,
    mut guns: Query<&mut MachineGun>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    if physics.is_paused() {
        return;
    }
    let dt = time.delta_secs();
    let now = time.elapsed_secs_wrapped();
    for (body, mut raft, mut place, parent) in &mut rafts {
        let hull = parent.parent();
        let Ok(frame) = frames.get(hull) else {
            continue;
        };
        let raft = &mut *raft;
        match raft.state {
            State::Stowed => {
                if let Some(fitting) = raft.next.take() {
                    raft.fit(&mut commands, &server, body, fitting);
                    raft.state = State::Swinging(0.0, true);
                    raft.turned = true;
                    let at = place.translation;
                    cues.write(SoundCue::at(Sfx::Deploy, frame.transform_point(at)));
                } else if let Ok(sway) = ships.get(raft.ship) {
                    *place = *sway * Transform::from_translation(STOWED);
                }
            }
            State::Swinging(share, out) => {
                let step = if out { dt } else { -dt } / SWING;
                let share = (share + step).clamp(0.0, 1.0);
                raft.state = State::Swinging(share, out);
                *place = swung(share, raft.turned);
                if !raft.turned {
                    let near = ((share - 0.8) / 0.2).clamp(0.0, 1.0);
                    place.translation = place.translation.lerp(raft.lifted.translation, near);
                    place.rotation = place.rotation.slerp(raft.lifted.rotation, near);
                }
                if out && share >= 1.0 {
                    raft.state = State::Out;
                    raft.at = ASTERN.xz();
                    raft.heading = PI;
                    raft.course = PI;
                    raft.speed = 0.0;
                    raft.backing = 0.0;
                    raft.look = 0.0;
                    raft.nearest = f32::MAX;
                    raft.stuck = 0.0;
                } else if !out && share <= 0.0 {
                    raft.strip(&mut commands);
                    raft.state = State::Stowed;
                }
            }
            State::Out | State::Home => {
                let player = car.single().ok().map(|car| car.translation);
                let world = frame.transform_point(Vec3::new(raft.at.x, 0.0, raft.at.y));
                let local = player.map(|at| frame.affine().inverse().transform_point3(at).xz());
                let away = local.map_or(f32::MAX, |at| at.distance(raft.at));
                if raft.state == State::Out && away > LOST {
                    raft.state = State::Home;
                }
                let berth = ASTERN.xz();
                let goal = match (raft.state, local) {
                    (State::Out, Some(car)) => match raft.fitting {
                        Some(Fitting::Mine) => car,
                        fitting => {
                            let off = if fitting.is_some() { CIRCLE } else { VISIT };
                            let from = (raft.at - car).normalize_or(Vec2::Y);
                            car + Vec2::from_angle(0.5 * raft.round).rotate(from) * off
                        }
                    },
                    // Around to astern first, then up to the ship.
                    _ if raft.at.y < berth.y + 1.0 => berth + Vec2::new(0.0, 6.0),
                    _ => berth,
                };
                raft.look -= dt;
                if raft.look <= 0.0 {
                    raft.look = LOOK;
                    let course = raft.steer(goal, frame, &spatial, &terrain);
                    // With no way clear it turns where it lies.
                    raft.course = course.unwrap_or(wrapped(raft.heading + 1.5));
                    let blocked = course.is_none();
                    let left = raft.at.distance(goal);
                    let slow = blocked || (raft.fitting.is_none() && left < 4.0);
                    raft.speed = raft.speed.min(if slow { 0.3 } else { SPEED });
                }
                let off = wrapped(raft.course - raft.heading);
                let turned = wrapped(raft.heading + off.clamp(-TURN * dt, TURN * dt));
                let left = raft.at.distance(goal);
                let wanted = (SPEED * (1.0 - off.abs() / 1.6).max(0.1)).min(0.6 + left * 0.5);
                raft.speed += (wanted - raft.speed).clamp(-3.0 * GAIN * dt, GAIN * dt);
                raft.backing -= dt;
                if raft.backing > 0.0 {
                    raft.speed = -BACK;
                }
                let next = raft.at + heading(turned).xz() * raft.speed * dt;
                if raft.fits(next, turned, frame, &spatial) {
                    (raft.at, raft.heading) = (next, turned);
                } else {
                    // Without turning, which swings its ends out.
                    let next = raft.at + heading(raft.heading).xz() * raft.speed * dt;
                    if raft.fits(next, raft.heading, frame, &spatial) {
                        raft.at = next;
                    } else if raft.backing > 0.0 {
                        (raft.backing, raft.speed) = (0.0, 0.0);
                    } else {
                        (raft.backing, raft.round) = (BACKING, -raft.round);
                    }
                }

                let pitch = 0.012 * raft.speed + 0.02 * (now * TAU / 2.4).sin();
                let roll = 0.05 * (now * TAU / 3.0).sin() - 0.12 * off.clamp(-1.0, 1.0);
                let up = 0.04 * (now * TAU / 3.6).sin();
                *place = Transform::from_xyz(raft.at.x, up, raft.at.y).with_rotation(
                    Quat::from_rotation_y(raft.heading)
                        * Quat::from_rotation_x(pitch)
                        * Quat::from_rotation_z(roll),
                );
                if raft.speed > 2.0 && (now / 0.3).fract() < dt / 0.3 {
                    let wake = frame.transform_point(*place * Vec3::new(0.0, -0.1, 2.9));
                    commands.burst(move |p| particles::splash(p, wake, 0.35));
                }

                match raft.fitting {
                    Some(Fitting::MachineGun) => {
                        let eye = world + Vec3::Y * 1.2;
                        let target = player.filter(|&at| {
                            let to = at - eye;
                            let clear = Dir3::new(to).is_ok_and(|way| {
                                let filter = raft.obstacles();
                                let length = to.length() - 2.0;
                                spatial
                                    .cast_ray(eye, way, length.max(0.0), true, &filter)
                                    .is_none()
                            });
                            raft.state == State::Out && to.length() < REACH && clear
                        });
                        for part in children.iter_descendants(body) {
                            if let Ok(mut gun) = guns.get_mut(part) {
                                gun.target = target;
                            }
                        }
                    }
                    Some(Fitting::Mine) if raft.state == State::Out => {
                        if away < raft.nearest - 0.5 {
                            raft.nearest = away;
                            raft.stuck = 0.0;
                        } else {
                            raft.stuck += dt;
                        }
                        if away < LAY || raft.stuck > STUCK {
                            raft.strip(&mut commands);
                            let at = (*place * (STERN + Vec3::Z * 1.3)).with_y(MINE_DEPTH);
                            let mine = model(&mut commands, &server, hull, "ships/mine.glb", at);
                            commands
                                .entity(mine)
                                .insert((Name::new("Sea mine"), SeaMine::default()));
                            let at = frame.transform_point(at.with_y(0.0));
                            commands.burst(move |p| particles::splash(p, at, 0.9));
                            cues.write(SoundCue::at(Sfx::Splash, at).gain(0.6));
                            raft.state = State::Home;
                        }
                    }
                    _ => {}
                }
                if raft.state == State::Home && raft.at.distance(berth) < 1.2 {
                    raft.state = State::Swinging(1.0, false);
                    raft.turned = false;
                    raft.lifted = *place;
                }
            }
        }
    }
}

/// The boat's place this far over the stern: up, aft, round if it is
/// `turned`, and down.
fn swung(share: f32, turned: bool) -> Transform {
    let part = |from: f32, to: f32| {
        let t = ((share - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let aft = part(0.15, 0.6);
    let up = LIFT * part(0.0, 0.2);
    let down = (STOWED.y + LIFT) * part(0.75, 1.0);
    let at = Vec3::new(
        STOWED.x,
        STOWED.y + up - down,
        STOWED.z + (ASTERN.z - STOWED.z) * aft,
    );
    let turn = if turned { PI * part(0.5, 0.8) } else { 0.0 };
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn))
}
