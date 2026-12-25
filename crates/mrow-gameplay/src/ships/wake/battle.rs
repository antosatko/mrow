//! The wrecks' guns and what hurts them. They shoot at where they take the
//! player to be (`hunt.rs`), not at where the player is. Mounts can be shot
//! out one by one, and the searchlight too.

use avian3d::prelude::*;
use bevy::prelude::*;

use super::{
    Fight, GLOW, LUMENS, Role, Stage, WAKING, Woken,
    hunt::{Eyes, Hunt},
    voyage,
};
use crate::{
    audio::{Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    car::Car,
    environment::MistLamp,
    particles::{self, Burst as _},
    ships::{
        guns::Gun,
        hitboxes::{End, ShipPart},
        mounts::{MachineGun, Turntable},
    },
    weapons::{Shootable, ShotRng, WeaponAssets, explosion},
};

/// What it takes to shoot out a gun, a machine gun and the searchlight, and
/// the share of the ship's health that goes with it.
const MOUNT: (f32, f32, f32) = (450.0, 160.0, 260.0);
const LOSS: f32 = 0.06;
/// How much more a hit on the engine room does.
const ENGINE: f32 = 1.5;
/// The share of her health under which the captain gives up the hunt; before
/// that nothing sinks her.
pub(super) const LAST: f32 = 0.35;
/// Seconds between salvos of the big one and of a gunboat; the share of
/// health under which the big one's after guns join in; and how much quicker
/// all get toward the end.
const SALVO: (f32, f32) = (6.5, 5.0);
const CORNERED: f32 = 0.7;
const HURRY: f32 = 0.35;
/// How much quicker they shoot once the player broke the silence for the
/// dead.
const WRATH: f32 = 0.7;
/// How much of the way the player will have gone guns aim for, and how far
/// off they may be (m), seeing the player and not.
const LEAD: f32 = 0.55;
const SCATTER: (f32, f32) = (7.0, 17.0);
/// Seconds they go on shelling a place where nothing shows any more.
const HOPES: f32 = 13.0;
/// How far a gunboat's own guns reach out for a player nobody sees.
const BOAT_REACH: f32 = 130.0;
/// How near a helicopter or the car may come before the machine guns shoot
/// at it whoever is hunting whom, and how fast their rounds fly.
const AIR: f32 = 145.0;
const BESIDE: f32 = 90.0;
const ROUND: f32 = 360.0;
/// Reach of the machine guns, and the seconds one ship's fire before the next
/// one's take over.
const REACH: f32 = 200.0;
const TURN: f32 = 4.0;
/// Seconds a hit makes a dark ship glow again.
const FLARES_UP: f32 = 2.6;

impl Woken {
    /// Whether its searchlight still burns.
    pub(super) fn sees(&self) -> bool {
        self.sunk.is_none() && !self.broken.contains(&ShipPart::Searchlight)
    }
}

/// What a mount takes before it is out of the fight; nothing for the rest.
fn toughness(part: ShipPart) -> Option<f32> {
    match part {
        ShipPart::Turret(_) => Some(MOUNT.0),
        ShipPart::MachineGun(_) => Some(MOUNT.1),
        ShipPart::Searchlight => Some(MOUNT.2),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hurt(
    mut damage: MessageReader<PlatedDamage>,
    mut fight: ResMut<Fight>,
    mut ships: Query<(Entity, &mut Woken, &mut Plated, &GlobalTransform)>,
    parts: Query<(&ShipPart, &GlobalTransform)>,
    children: Query<&Children>,
    colliders: Query<(), With<Collider>>,
    assets: Res<WeaponAssets>,
    mut rng: ResMut<ShotRng>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    if fight.stage == Stage::Home {
        damage.clear();
        return;
    }
    let mut dead = Vec::new();
    for hit in damage.read() {
        let Ok((_, mut ship, mut hull, place)) = ships.get_mut(hit.body) else {
            continue;
        };
        if ship.sunk.is_some() {
            continue;
        }
        // Shots already on the way are forgiven.
        if fight.mourning > 0.0 && fight.mourning < super::MOURNING - super::GRACE {
            fight.mourning = 0.0;
            fight.wrath = true;
        }
        ship.flare = FLARES_UP;
        let mut amount = hit.amount;
        if let Ok((&part, at)) = parts.get(hit.part) {
            if part == ShipPart::Engine {
                amount *= ENGINE;
            }
            // The smaller mounts of a gunboat hold half as much.
            let small = if ship.ship.big() { 1.0 } else { 0.5 };
            if let Some(most) = toughness(part)
                && !ship.broken.contains(&part)
            {
                let index = (ship.worn.iter()).position(|(other, _)| *other == part);
                let index = index.unwrap_or_else(|| {
                    ship.worn.push((part, 0.0));
                    ship.worn.len() - 1
                });
                ship.worn[index].1 += hit.amount;
                if ship.worn[index].1 >= most * small {
                    ship.broken.push(part);
                    amount += ship.whole * LOSS;
                    let at = at.translation();
                    explosion(&mut commands, &assets, &mut rng, at, Vec3::Y, 3.5);
                    if part == ShipPart::Searchlight {
                        cues.write(SoundCue::at(Sfx::ShipLament, at).gain(0.7));
                    }
                }
            }
        }
        hull.health -= amount;
        if ship.role == Role::Captain && fight.stage != Stage::LastRun {
            hull.health = hull.health.max(ship.whole * LAST);
        }
        if hull.health > 0.0 {
            continue;
        }
        ship.sunk = Some(0.0);
        dead.push((hit.body, ship.role, place.translation()));
    }
    for (body, role, at) in dead {
        explosion(
            &mut commands,
            &assets,
            &mut rng,
            at + Vec3::Y * 2.5,
            Vec3::Y,
            9.0,
        );
        fight.fallen = at;
        fight.wrath = false;
        fight.mourning = super::MOURNING;
        go_under(&mut commands, &mut cues, &children, &colliders, body, at);
        if role != Role::Captain {
            let captain = (ships.iter()).find(|(_, ship, ..)| ship.role == Role::Captain);
            if let Some((.., place)) = captain {
                cues.write(SoundCue::at(Sfx::ShipLament, place.translation()));
            }
        }
    }
    // Nobody stays afloat without her: they follow her down one by one.
    let lost =
        (ships.iter()).any(|(_, ship, ..)| ship.role == Role::Captain && ship.sunk.is_some());
    if !lost {
        return;
    }
    for (body, mut ship, mut hull, place) in &mut ships {
        let waits = super::MOURNING - 4.0 - 2.5 * ship.turn as f32;
        if ship.sunk.is_none() && fight.mourning < waits {
            ship.sunk = Some(0.0);
            hull.health = 0.0;
            let at = place.translation();
            go_under(&mut commands, &mut cues, &children, &colliders, body, at);
        }
    }
}

/// Lets a hull go: nothing touches it any more.
fn go_under(
    commands: &mut Commands,
    cues: &mut MessageWriter<SoundCue>,
    children: &Query<&Children>,
    colliders: &Query<(), With<Collider>>,
    body: Entity,
    at: Vec3,
) {
    cues.write(SoundCue::at(Sfx::WreckSink, at));
    let shapes = (children.iter_descendants(body)).filter(|part| colliders.contains(*part));
    for shape in shapes.chain([body]) {
        commands.entity(shape).insert(ColliderDisabled);
    }
}

/// Trains the guns where the player is taken to be, and opens fire.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn attack(
    time: Res<Time>,
    fight: Res<Fight>,
    hunt: Res<Hunt>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    flyers: Query<(&GlobalTransform, &LinearVelocity), With<Shootable>>,
    eyes: Eyes,
    mut ships: Query<(&mut Woken, &Plated, &GlobalTransform)>,
    mut tables: Query<&mut Turntable>,
    mut guns: Query<(&mut Gun, &mut Transform, &GlobalTransform), Without<Car>>,
    mut small: Query<(&mut MachineGun, &ChildOf)>,
    mut rng: ResMut<ShotRng>,
) {
    let Ok((car, velocity)) = cars.single() else {
        return;
    };
    let last = fight.stage == Stage::LastRun;
    let peace = !fight.stage.fighting() || fight.mourning > 0.0;
    // On her last run she no longer looks: they fire at what moves.
    let (mark, speed) = if hunt.chasing || last {
        (car.translation, velocity.0.with_y(0.0))
    } else {
        (hunt.known, Vec3::ZERO)
    };
    let scatter = if hunt.chasing { SCATTER.0 } else { SCATTER.1 };
    let shells = !peace && (hunt.chasing || last || hunt.cold < HOPES);
    let turn = (fight.clock / TURN) as u32 % 3;
    for (mut ship, hull, place) in &mut ships {
        let up = ship.sunk.is_none();
        let to = place.affine().inverse().transform_point3(mark);
        let bearing = (-to.x).atan2(-to.z);
        for mut table in &mut tables {
            if up
                && !peace
                && !table.light
                && table.ship == ship.look
                && !ship.broken.contains(&ShipPart::Turret(table.end))
            {
                table.wanted = bearing;
            }
        }
        let big = ship.ship.big();
        let share = hull.health / ship.whole;
        // Whatever comes close: from the air first, then over land.
        let own = place.translation() + Vec3::Y * 4.0;
        let flyer = (flyers.iter())
            .map(|(at, drive)| (at.translation(), drive.0))
            .find(|(at, _)| at.distance(own) < AIR)
            .map(|(at, drive)| at + drive * at.distance(own) / ROUND);
        let body = car.translation + Vec3::Y * 0.4;
        let beside = || (body.distance(own) < BESIDE && eyes.clear(body, own)).then_some(body);
        let close = (up && !peace).then(|| flyer.or_else(beside)).flatten();
        for (mut gun, mount) in &mut small {
            let Ok(table) = tables.get(mount.parent()) else {
                continue;
            };
            if table.ship != ship.look {
                continue;
            }
            if ship.broken.contains(&ShipPart::MachineGun(table.end)) {
                gun.target = None;
                continue;
            }
            let shoots = up
                && !peace
                && hunt.chasing
                && ship.turn == turn
                && to.length() < REACH
                && (!big || share < CORNERED);
            gun.target = close.or(shoots.then_some(body));
        }
        if !up {
            continue;
        }
        ship.due -= time.delta_secs();
        if ship.due > 0.0 {
            continue;
        }
        if !shells || !(big || hunt.chasing || to.length() < BOAT_REACH) {
            // Not the very moment there is something to shoot at.
            ship.due = 0.9;
            continue;
        }
        let every = if big { SALVO.0 } else { SALVO.1 };
        let wrath = if fight.wrath { WRATH } else { 1.0 };
        ship.due = every * wrath * (1.0 - HURRY * (1.0 - share)) * (0.85 + 0.3 * rng.next());
        for (mut gun, mut barrels, at) in &mut guns {
            let end = if gun.aft { End::Aft } else { End::Fore };
            if gun.ship != ship.look
                || ship.broken.contains(&ShipPart::Turret(end))
                || (gun.aft && big && share > CORNERED)
            {
                continue;
            }
            let caliber = gun.caliber();
            let off = rng.jitter() * Vec3::new(1.0, 0.0, 1.0) * scatter;
            let target = mark + speed * caliber.flight * LEAD + off;
            let throw = caliber.lob(at.translation(), target);
            barrels.rotation = Quat::from_rotation_x(throw.y.atan2(throw.xz().length()));
            gun.target = Some(target);
            gun.due = Some(if gun.aft { 0.7 } else { 0.0 });
        }
    }
}

/// Smoke and flames on ships that are hurt, and their ghostly light: they put
/// it out in the fog, and hits make it flare. On the way home it turns warm.
pub(super) fn smoulder(
    time: Res<Time>,
    fight: Res<Fight>,
    mut ships: Query<(&mut Woken, &Plated, &GlobalTransform)>,
    mut glows: Query<(&mut PointLight, &mut MistLamp, &ChildOf), With<super::Ghost>>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    let home = fight.stage == Stage::Home;
    let lit = match fight.stage {
        Stage::Waking => (fight.clock / WAKING).clamp(0.0, 1.0),
        // They go dark as the fog comes in.
        Stage::Fog => 1.0 - 0.94 * (fight.clock / 8.0).min(1.0),
        Stage::LastRun => 0.06 + 0.94 * (fight.clock / 6.0).min(1.0),
        Stage::Home => super::home::shine(fight.clock),
        _ => 1.0,
    };
    let warmth = if home {
        super::home::warmth(fight.clock)
    } else {
        0.0
    };
    let tint = GLOW + (super::home::WARM + GLOW * -1.0) * warmth;
    // Unsteady, like something shorted by the sea, until it is at peace.
    let now = time.elapsed_secs_wrapped();
    let flicker = 0.8 + 0.2 * (1.0 - warmth) * (now * 9.0).sin() * (now * 2.3).sin();
    for (mut light, mut mist, look) in &mut glows {
        let Some((ship, ..)) = (ships.iter()).find(|(ship, ..)| ship.look == look.parent()) else {
            continue;
        };
        let left = (ship.sunk).map_or(1.0, |age| (1.0 - age / voyage::SINKING * 1.6).max(0.0));
        let hit = (ship.flare / FLARES_UP).clamp(0.0, 1.0);
        let strength = lit.max(hit) * flicker * left;
        light.color = tint.into();
        light.intensity = LUMENS * strength;
        mist.tint = tint;
        mist.strength = 5.0 * strength;
    }
    for (mut ship, hull, place) in &mut ships {
        ship.smoke -= dt;
        ship.flare -= dt;
        let share = hull.health.max(0.0) / ship.whole;
        if home || ship.smoke > 0.0 || ship.sunk.is_some_and(|age| age > voyage::SINKING * 0.4) {
            continue;
        }
        ship.smoke = 0.12;
        let long = if ship.ship.big() { 14.0 } else { 7.5 };
        let mut spots = Vec::new();
        for part in &ship.broken {
            match part {
                ShipPart::Turret(End::Fore) => spots.push(-long),
                ShipPart::Turret(End::Aft) => spots.push(long),
                _ => {}
            }
        }
        if share < 0.5 {
            spots.push(0.0);
        }
        for z in spots {
            let at = place.transform_point(Vec3::new(0.0, 2.6, z));
            commands.burst(move |p| particles::flames(p, at, 1.6));
        }
    }
}
