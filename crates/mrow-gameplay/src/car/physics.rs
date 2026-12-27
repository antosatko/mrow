//! Raycast-wheel driving physics, run each fixed step: suspension springs,
//! tire grip, engine, brakes, and drag, applied as forces on the car body.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    AiCar, AiWheel, Car, CarControls, CarDamage, CarHit, CarMake, CarTelemetry, CarTuning,
    EngineCut, WaterLine, Wheel,
};

/// Vertical speed (m/s) at touchdown the suspension takes without damage:
/// about a 9 m fall.
const SAFE_LANDING: f32 = 13.0;
/// Anti-roll bar stiffness: force per metre of compression difference
/// between the two wheels of an axle, per kilogram of car.
const ANTI_ROLL: f32 = 28.0;
/// Largest suspension force per wheel, as a multiple of the car's weight
/// on that wheel, so a hard landing cannot catapult the car.
const MAX_LOAD: f32 = 5.0;
/// Share of a hard landing's blow left with a float ring round the car.
const RING_LANDING: f32 = 0.15;
/// Suspension length (m) under which a wheel counts as bottomed out.
const BOTTOMED_LENGTH: f32 = 0.06;
/// Extra tire friction computer-driven cars get, so they hold their line.
const AI_FRICTION: f32 = 1.25;
/// Share of its grip one keeps while shoved: held sideways in full, it would
/// not give way at all.
const SHOVED_GRIP: f32 = 0.28;
/// Share of their grip tires have on the roof of a train.
const ROOF_GRIP: f32 = 1.05;
/// What moves a car over the roof of a train going `FULL_WIND`, in m/s: the
/// wind toward its tail, and its swaying from side to side. In bends it
/// drifts outward, by this many seconds of the pull it feels.
const ROOF_WIND: f32 = 1.8;
const ROOF_SWAY: f32 = 0.1;
const ROOF_OUTWARD: f32 = 0.035;
const FULL_WIND: f32 = 30.0;
use crate::{
    GameMode,
    camera::CameraShake,
    deliveries::Deliveries,
    layers::GameLayer,
    railways::Carriage,
    swamp::Blessing,
    terrain::{ChunkFooting, Footing, Terrain, smoothstep},
    utilities::{Utility, UtilitySlots},
    weather::Weather,
};

/// Tires grip this much harder along the wheel under full braking, and the
/// brake may take `BRAKE_SHARE` of the plain grip (the rest still steers).
const BRAKE_GRIP: f32 = 1.4;
const BRAKE_SHARE: f32 = 1.2;
/// Share of its friction a locked wheel holds sideways at the least.
const LOCKED_GUIDE: f32 = 0.35;
/// Below this speed (m/s), with no throttle, the wheels hold the car where
/// it stands.
const HOLD_BELOW: f32 = 0.4;
/// How fast a held wheel goes back to where it stood, per second.
const HOLD_RETURN: f32 = 4.0;
/// A wheel shoved farther than this from its spot (m) holds where it is now.
const HOLD_REACH: f32 = 0.2;

/// Grip left on a surface with this normal: full up to about 30°, falling
/// to `least` (a share) by about 52°, so steep slopes cannot be climbed.
pub fn slope_traction(normal: Vec3, least: f32) -> f32 {
    least + (1.0 - least) * smoothstep(0.62, 0.86, normal.y)
}

/// How deep the body is in water whose surface is at `water`, from 0 (dry)
/// to 1 (fully under).
pub fn submersion(tuning: &CarTuning, body_center_y: f32, water: f32) -> f32 {
    let bottom = body_center_y - tuning.body_half_size.y;
    ((water - bottom) / (tuning.body_half_size.y * 2.0)).clamp(0.0, 1.0)
}

/// Finds the water's surface under each car, for `drive` to wade it.
pub(super) fn find_water_line(
    physics: Res<Time<Physics>>,
    terrain: Res<Terrain>,
    surf: Option<Res<crate::reefs::ReefSurf>>,
    mut cars: Query<(&Position, &mut WaterLine)>,
) {
    if physics.is_paused() {
        return;
    }
    for (position, mut line) in &mut cars {
        let (height, current) = terrain.height.water_over(position.0.xz());
        // Waves lift only the sea.
        let height = match &surf {
            Some(surf) if height <= crate::terrain::WATER_LEVEL => {
                height + surf.lift(position.0.xz())
            }
            _ => height,
        };
        line.set_if_neq(WaterLine { height, current });
    }
}

/// Drive inputs and contact state of one wheel, for `tire_forces`.
#[derive(Clone, Copy, Debug)]
pub struct TireInput {
    /// Velocity of the contact point along the wheel's forward and right
    /// directions.
    pub forward_speed: f32,
    pub side_speed: f32,
    /// Suspension force pressing the wheel on the ground.
    pub load: f32,
    /// Throttle in `[-1, 1]`: positive drives forward, negative reverses.
    pub drive: f32,
    /// Brake in `[0, 1]`.
    pub brake: f32,
    /// Locked by the handbrake: it slides, whichever way it goes.
    pub locked: bool,
    pub grip: f32,
    /// Multiplier on the friction limit, from the surface: its slope
    /// (`slope_traction`) and what it is made of (`Footing`).
    pub traction: f32,
    /// Multiplier on rolling resistance, from what the surface is made of.
    pub drag: f32,
    /// The car's mass carried by one wheel, divided by the time step: the
    /// force that cancels one m/s of slip in one step.
    pub slip_stiffness: f32,
    /// For a wheel holding a standing car: the force forward and to the
    /// right that takes up gravity and brings it back to its spot.
    pub hold: Option<Vec2>,
}

/// Forces along the wheel's forward and right directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TireForces {
    pub forward: f32,
    pub side: f32,
}

/// Tire model: drive and brake along the wheel, grip against sideways slip,
/// both limited to the friction circle of the wheel's load.
pub fn tire_forces(tuning: &CarTuning, input: TireInput) -> TireForces {
    let limit = input.load * tuning.friction * input.traction;
    if input.locked && input.hold.is_none() {
        // A sliding tire drags against the way it slides. It keeps a little
        // hold sideways, enough to stop straight but not to corner.
        let slip = Vec2::new(input.forward_speed, input.side_speed) * input.slip_stiffness;
        let drag = -slip.clamp_length_max(limit * tuning.handbrake_grip);
        let guided = slip.y.abs().min(limit * LOCKED_GUIDE);
        return TireForces {
            forward: drag.x,
            side: -slip.y.signum() * drag.y.abs().max(guided),
        };
    }
    let mut forward = 0.0;
    if input.drive > 0.0 {
        // The engine keeps pulling until close to top speed, where air drag
        // takes over.
        let headroom = 1.0
            - (input.forward_speed / tuning.top_speed)
                .clamp(0.0, 1.0)
                .powi(4);
        forward += input.drive * tuning.engine_force * 0.25 * headroom;
    } else if input.drive < 0.0 {
        let headroom = 1.0 - (-input.forward_speed / tuning.reverse_top_speed).clamp(0.0, 1.0);
        forward += input.drive * tuning.reverse_force * 0.25 * headroom;
    }
    // Brakes and rolling resistance never do more than stop the wheel this
    // step, so they cannot push the car backwards.
    let stop = (input.forward_speed * input.slip_stiffness).abs();
    // Like ABS, the brakes leave some of the grip to steer with.
    let braking = (tuning.brake_force * 0.25 * input.brake).min(limit * BRAKE_SHARE);
    let resist = braking + input.load * tuning.rolling_resistance * input.drag;
    forward -= resist.min(stop) * input.forward_speed.signum();

    let mut side = -input.side_speed * input.slip_stiffness * input.grip;
    if let Some(hold) = input.hold {
        forward = hold.x - input.forward_speed * input.slip_stiffness;
        side = hold.y - input.side_speed * input.slip_stiffness;
    }

    // The friction circle, stretched along the wheel while it brakes.
    let stretch = 1.0 + (BRAKE_GRIP - 1.0) * input.brake;
    let total = Vec2::new(forward / stretch, side).clamp_length_max(limit);
    TireForces {
        forward: total.x * stretch,
        side: total.y,
    }
}

pub(super) fn drive(
    time: Res<Time>,
    physics: Res<Time<Physics>>,
    controls: Res<CarControls>,
    tuning: Res<CarTuning>,
    damage: Res<CarDamage>,
    mut shake: ResMut<CameraShake>,
    mut hits: MessageWriter<CarHit>,
    spatial: SpatialQuery,
    mut cars: Query<
        (
            Entity,
            Ref<Position>,
            &Rotation,
            &WaterLine,
            Forces,
            Option<(&AiCar, &CarMake)>,
        ),
        Or<(With<Car>, With<AiCar>)>,
    >,
    mut wheels: Query<&mut Wheel>,
    children: Query<&Children>,
    mode: Res<GameMode>,
    slots: Res<UtilitySlots>,
    (weather, deliveries, blessing, cut): (
        Res<Weather>,
        Res<Deliveries>,
        Res<Blessing>,
        Res<EngineCut>,
    ),
    (footings, moving): (
        Query<&ChunkFooting>,
        Query<
            (&Position, &LinearVelocity, &AngularVelocity),
            (With<Carriage>, Without<Car>, Without<AiCar>),
        >,
    ),
) {
    // Forces applied while paused would pile up and all act on the first
    // step after unpausing.
    let dt = time.delta_secs();
    if dt <= 0.0 || physics.is_paused() {
        return;
    }
    let player_tuning = *tuning;
    // Rain makes the ground slippery for everyone, each kind as much as it
    // soaks (`Footing`). Zen drives are spared.
    let wet = if mode.is_zen() { 0.0 } else { weather.wet() };
    let soft = if slots.working(Utility::FloatRing) {
        RING_LANDING
    } else {
        1.0
    };
    for (car, position, rotation, water, mut forces, ai) in &mut cars {
        // Its mass is only worked out in its first physics step, which
        // comes after this: until then it weighs next to nothing, and its
        // suspension would launch it.
        if position.is_added() {
            continue;
        }
        // Computer-driven cars use their own controls, grip harder, and
        // neither shake the camera nor take damage.
        let (controls, tuning, engine_share) = match ai {
            Some((ai, make)) => (
                ai.controls,
                CarTuning {
                    friction: make.tuning.friction
                        * AI_FRICTION
                        * 1.0f32.lerp(SHOVED_GRIP, ai.shoved),
                    front_grip: 1.0,
                    rear_grip: 1.0,
                    ..make.tuning
                },
                1.0,
            ),
            None => {
                let mut tuning = player_tuning;
                // Sucked onto it, the car climbs any slope.
                if slots.working(Utility::Suction) {
                    tuning.slope_grip = 1.0;
                }
                tuning.friction *= blessing.boon();
                {
                    let share = if cut.0 {
                        0.0
                    } else {
                        damage.engine_share() * deliveries.engine_share()
                    };
                    (*controls, tuning, share)
                }
            }
        };
        let player = ai.is_none();
        let filter = SpatialQueryFilter::from_mask(GameLayer::Ground).with_excluded_entities([car]);
        let up = rotation.0 * Vec3::Y;
        let Ok(down) = Dir3::new(-up) else {
            continue;
        };
        let body_velocity = forces.linear_velocity();
        let ray_length = tuning.rest_length + tuning.wheel_radius;
        let submerged = submersion(&tuning, position.0.y, water.height);
        // Water, damage and heavy cargo sap the engine; a wrecked car has none.
        let engine = (1.0 - (1.0 - tuning.water_engine) * submerged) * engine_share;

        // The car's wheels, and last step's suspension lengths for the
        // anti-roll bars.
        let mut wheel_entities = [Entity::PLACEHOLDER; 4];
        let mut count = 0;
        let mut lengths = [tuning.rest_length; 4];
        for child in children.get(car).into_iter().flatten() {
            if let Ok(wheel) = wheels.get(*child)
                && count < wheel_entities.len()
            {
                lengths[wheel.index] = wheel.length;
                wheel_entities[count] = *child;
                count += 1;
            }
        }
        let mounts = tuning.wheel_mounts();
        let mut grounded_wheels = 0;
        let mut ride = Vec3::ZERO;

        for &entity in &wheel_entities[..count] {
            let Ok(mut wheel) = wheels.get_mut(entity) else {
                continue;
            };
            wheel.before = (wheel.length, wheel.spin);
            let mount = position.0 + rotation.0 * mounts[wheel.index];
            // A car that slips back along a train's roof still goes where it is
            // steered, unless it is backing up.
            let slips = wheel.carried.length() > 1.0
                && controls.throttle >= 0.0
                && (body_velocity - wheel.carried).dot(rotation.0 * Vec3::NEG_Z) < -0.1;
            let steer = if wheel.front {
                controls.steer_angle * if slips { -1.0 } else { 1.0 }
            } else {
                0.0
            };
            let wheel_rotation = rotation.0 * Quat::from_rotation_y(steer);
            let wheel_forward = wheel_rotation * Vec3::NEG_Z;

            let was_grounded = wheel.grounded;
            let Some(hit) = spatial.cast_ray(mount, down, ray_length, true, &filter) else {
                wheel.grounded = false;
                wheel.hold = None;
                wheel.slip = 0.0;
                wheel.length = tuning.rest_length;
                wheel.spin += forward_spin(&tuning, body_velocity, wheel_forward, dt) * 0.98;
                continue;
            };
            wheel.grounded = true;
            grounded_wheels += 1;
            wheel.length = (hit.distance - tuning.wheel_radius).max(0.0);
            let contact = mount + down.as_vec3() * hit.distance;
            // On a train's roof, the car drives relative to the train.
            // Each wheel goes round with it in a bend, which turns the car.
            let train = moving.get(hit.entity).ok();
            let carried = train.map_or(Vec3::ZERO, |(middle, speed, spin)| {
                speed.0
                    + spin.0.cross(contact - middle.0)
                    + roof_drift(speed.0, spin.0, time.elapsed_secs())
            });
            let riding = carried.length() > 1.0;
            wheel.carried = carried;
            ride = carried;
            let point_velocity = forces.velocity_at_point(contact) - carried;

            // Suspension: spring on compression, damper on its rate.
            let compression = tuning.rest_length - wheel.length;
            let rate = point_velocity.dot(up);
            // A hard landing shakes the camera.
            if player && !was_grounded && rate < -3.0 {
                shake.add(((-rate - 3.0) * 0.06).min(0.5));
            }
            // Only a long fall hurts; the ground does no other damage.
            if player && !was_grounded && -rate > SAFE_LANDING {
                hits.write(CarHit::world((-rate - SAFE_LANDING) * soft));
            }
            // The anti-roll bar pushes this wheel down harder the more it is
            // compressed than its axle partner, keeping the body level.
            let partner = tuning.rest_length - lengths[wheel.index ^ 1];
            let anti_roll = ANTI_ROLL * tuning.mass * (compression - partner);
            let max_load = MAX_LOAD * tuning.mass * 9.81 / 4.0;
            let load = (tuning.spring * compression - tuning.damper * rate + anti_roll)
                .clamp(0.0, max_load);
            forces.apply_force_at_point(up * load, mount);

            // Tire: directions on the ground plane.
            let normal = hit.normal;
            // The ground's own footing; bridges, towns and buildings are paved.
            let footing = footings
                .get(hit.entity)
                .map_or(Footing::PAVED, |chunk| chunk.at(contact.xz()));
            let eased = footing.eased(tuning.off_road);
            let forward = (wheel_forward - normal * wheel_forward.dot(normal)).normalize_or_zero();
            let right = forward.cross(normal).normalize_or_zero();
            let forward_speed = point_velocity.dot(forward);
            let grip = if wheel.front {
                tuning.front_grip
            } else {
                tuning.rear_grip
            };
            // The handbrake locks the rear wheels and takes the engine off all
            // four.
            let locked = controls.handbrake && !wheel.front;
            let throttle = if controls.handbrake {
                0.0
            } else {
                controls.throttle
            };
            // Standing without throttle, the wheel keeps its spot, on a slope
            // or pushed by a current. Nothing holds it on a moving train.
            let slow = point_velocity.length() < HOLD_BELOW;
            wheel.hold = (slow && throttle.abs() < 0.02 && !riding).then(|| {
                let kept = (wheel.hold).filter(|spot| spot.distance(contact) < HOLD_REACH);
                kept.unwrap_or(contact)
            });
            let hold = wheel.hold.map(|spot| {
                let share = tuning.mass * 0.25;
                let back = (spot - contact) * HOLD_RETURN / dt;
                let push = (Vec3::Y * 9.81 + back) * share;
                Vec2::new(push.dot(forward), push.dot(right))
            });
            let tire = tire_forces(
                &tuning,
                TireInput {
                    forward_speed,
                    side_speed: point_velocity.dot(right),
                    load,
                    // All-wheel drive, so the car climbs hills.
                    drive: throttle * engine,
                    brake: controls.brake,
                    locked,
                    grip,
                    traction: slope_traction(normal, tuning.slope_grip)
                        * eased.grip(wet)
                        * if train.is_some() { ROOF_GRIP } else { 1.0 },
                    // The freed ghost carries the car over mud.
                    drag: if player && blessing.on() {
                        eased.drag.min(1.0)
                    } else {
                        eased.drag
                    },
                    slip_stiffness: tuning.mass * 0.25 / dt,
                    hold,
                },
            );
            forces.apply_force_at_point(forward * tire.forward + right * tire.side, contact);
            wheel.contact = contact;
            wheel.footing = footing;
            wheel.normal = normal;
            wheel.in_water = contact.y < water.height + 0.2;
            let locked = locked || controls.brake >= 1.0;
            let side_slip = point_velocity.dot(right).abs();
            let forward_slip = if locked { forward_speed.abs() } else { 0.0 };
            wheel.slip = side_slip + forward_slip * 0.6;
            if !(controls.handbrake && !wheel.front) {
                wheel.spin += forward_speed / tuning.wheel_radius * dt;
            }
        }

        let airborne = grounded_wheels == 0;
        // On a train the wind would push it off the back.
        let through = body_velocity - ride;
        let speed = through.length();
        if speed > 0.0 {
            forces.apply_force(-through * speed * tuning.air_drag);
        }
        // Downforce grows with the square of forward speed and presses the
        // wheels into the ground, adding grip in fast corners.
        let forward_speed = body_velocity.dot(rotation.0 * Vec3::NEG_Z);
        // Upside down in the air it would be lift, enough to fly on.
        if !airborne || up.y > 0.0 {
            forces.apply_force(-up * tuning.downforce * forward_speed * forward_speed);
        }
        if submerged > 0.0 {
            // Water slows the car toward its own speed, so a river carries it.
            let through = body_velocity - Vec3::new(water.current.x, 0.0, water.current.y);
            forces.apply_force(-through * tuning.mass * tuning.water_drag * submerged);
        }
    }
}

/// How a car slips over the roof of a train that goes at `velocity` and turns
/// at `spin`: like a moving belt under it, so that staying in place takes
/// throttle, and gives the wheels the roll they need to steer.
fn roof_drift(velocity: Vec3, spin: Vec3, seconds: f32) -> Vec3 {
    let share = (velocity.length() / FULL_WIND).min(1.5);
    let ahead = velocity.normalize_or_zero();
    let gusts = 1.0 + 0.3 * (seconds * 0.9).sin() + 0.15 * (seconds * 2.3).sin();
    let sway = (seconds * 0.8).sin() + 0.4 * (seconds * 1.9).sin();
    -ahead * ROOF_WIND * share * gusts + ahead.cross(Vec3::Y) * ROOF_SWAY * share * sway
        - spin.cross(velocity) * ROOF_OUTWARD
}

fn forward_spin(tuning: &CarTuning, velocity: Vec3, forward: Vec3, dt: f32) -> f32 {
    velocity.dot(forward) / tuning.wheel_radius * dt
}

pub(super) fn update_telemetry(
    time: Res<Time>,
    cars: Query<(&Rotation, &LinearVelocity), With<Car>>,
    wheels: Query<&Wheel, Without<AiWheel>>,
    mut telemetry: ResMut<CarTelemetry>,
) {
    let Ok((rotation, velocity)) = cars.single() else {
        return;
    };
    let forward = rotation.0 * Vec3::NEG_Z;
    let speed = velocity.0.dot(forward);
    let grounded = wheels.iter().filter(|wheel| wheel.grounded).count() as u8;
    let bottomed = wheels
        .iter()
        .any(|wheel| wheel.grounded && wheel.length < BOTTOMED_LENGTH);
    let odometer = telemetry.odometer + velocity.0.length() * time.delta_secs();
    let carried = (wheels.iter().find(|wheel| wheel.grounded))
        .map_or(telemetry.carried, |wheel| wheel.carried);
    let next = CarTelemetry {
        speed,
        rolling: speed - carried.dot(forward),
        carried,
        odometer,
        grounded_wheels: grounded,
        bottomed,
    };
    telemetry.set_if_neq(next);
}
