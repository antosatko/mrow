//! The clocks in the gables of railway stations: they show the hour, and
//! break when shot. In Adventure, where that has a price, they are wired
//! (`places/fuse.rs`) and run backwards, a minute every second. A broken one
//! hangs there until the next day (`Visits::stopped`); what breaking it calls up is `railways/armoured.rs`.

use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use std::f32::consts::TAU;

use super::fuse;
use crate::{
    audio::{Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    layers::GameLayer,
    mode::GameMode,
    particles::{self, Burst as _},
    terrain::RailStop,
    visits::Visits,
    weather::Weather,
};

/// Where it hangs in the station's frame, on the side toward the town.
const GABLE: Vec3 = Vec3::new(0.0, 5.92, -16.2);
/// Its case, about that: a drum.
const CASE: (f32, f32) = (0.9, 0.5);
/// What it takes.
const HEALTH: f32 = 45.0;

#[derive(Component)]
pub(crate) struct StationClock {
    stop: RailStop,
    pub(super) wired: bool,
}

/// A clock whose model is yet to be hung.
#[derive(Component)]
pub(super) struct Unhung {
    broken: bool,
    wired: bool,
}

/// A hand, how many times it goes round in a day, and whether it is a wired
/// clock's.
#[derive(Component)]
pub(super) struct Hand(f32, bool);

/// The player has just broken the clock of this station.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct ClockBroken(pub RailStop);

/// What a station is remembered by.
pub(crate) fn key(stop: &RailStop) -> IVec2 {
    stop.middle.xz().round().as_ivec2()
}

/// Hangs the clock of the station `stop`, placed at `place` in `chunk`.
pub(super) fn hang(
    commands: &mut Commands,
    chunk: Entity,
    place: Transform,
    stop: RailStop,
    (visits, weather, mode): (&Visits, &Weather, GameMode),
) {
    let broken = visits.stopped(key(&stop), weather.today());
    let wired = mode.has_enemies();
    let mut clock = commands.spawn((
        Name::new("Station clock"),
        Unhung { broken, wired },
        place.mul_transform(Transform::from_translation(GABLE)),
        Visibility::default(),
        ChildOf(chunk),
    ));
    if !broken {
        clock.insert((
            StationClock { stop, wired },
            Plated { health: HEALTH },
            RigidBody::Static,
            CollisionLayers::new([GameLayer::Ground, GameLayer::Prop], LayerMask::ALL),
            Collider::compound(vec![(
                Vec3::NEG_Z * CASE.1 / 2.0,
                Quat::from_rotation_x(TAU / 4.0),
                Collider::cylinder(CASE.0, CASE.1),
            )]),
        ));
    }
}

pub(super) fn draw(
    unhung: Query<(Entity, &Unhung)>,
    server: Res<AssetServer>,
    mut commands: Commands,
) {
    for (entity, clock) in &unhung {
        let file = if clock.broken {
            "props/station-clock-broken.glb"
        } else {
            "props/station-clock.glb"
        };
        commands.entity(entity).remove::<Unhung>();
        if clock.wired {
            fuse::wire(&mut commands, &server, entity, clock.broken);
        }
        let wired = clock.wired;
        commands
            .spawn((
                WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(file))),
                Transform::default(),
                ChildOf(entity),
            ))
            .observe(
                move |ready: On<WorldInstanceReady>,
                      children: Query<&Children>,
                      names: Query<&Name>,
                      mut commands: Commands| {
                    fit_hands(ready.entity, wired, &children, &names, &mut commands);
                },
            );
    }
}

fn fit_hands(
    look: Entity,
    wired: bool,
    children: &Query<&Children>,
    names: &Query<&Name>,
    commands: &mut Commands,
) {
    for part in children.iter_descendants(look) {
        let turns = match names.get(part).map(Name::as_str) {
            Ok("1-hour") => 2.0,
            Ok("2-minute") => 24.0,
            _ => continue,
        };
        commands.entity(part).insert(Hand(turns, wired));
    }
}

/// Shows the hour. The faces look along -Z, so clockwise is about +Z.
pub(super) fn tell(
    weather: Res<Weather>,
    time: Res<Time<Physics>>,
    mut hands: Query<(&Hand, &mut Transform)>,
) {
    let right = weather.hour() / 24.0;
    let wrong = 1.0 - (fuse::beat(&time).floor() / 1440.0).fract();
    for (hand, mut place) in &mut hands {
        let day = if hand.1 { wrong } else { right };
        place.rotation = Quat::from_rotation_z((day * hand.0).fract() * TAU);
    }
}

/// Breaks the clocks that have been shot enough.
#[allow(clippy::too_many_arguments)]
pub(super) fn smash(
    mut damage: MessageReader<PlatedDamage>,
    mut clocks: Query<(&StationClock, &mut Plated, &GlobalTransform)>,
    weather: Res<Weather>,
    mut visits: ResMut<Visits>,
    mut broken: MessageWriter<ClockBroken>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    for hit in damage.read() {
        let Ok((clock, mut case, place)) = clocks.get_mut(hit.body) else {
            continue;
        };
        if case.health <= 0.0 {
            continue;
        }
        case.health -= hit.amount;
        if case.health > 0.0 {
            continue;
        }
        let (at, out) = (place.translation(), *place.forward());
        cues.write(SoundCue::at(Sfx::ClockBreak, at));
        commands.burst(move |p| particles::pop(p, at + out * 0.4, 1.4));
        visits.stop(key(&clock.stop), weather.today());
        broken.write(ClockBroken(clock.stop));
        commands
            .entity(hit.body)
            .despawn_children()
            .remove::<(StationClock, Plated, RigidBody, Collider)>()
            .insert(Unhung {
                broken: true,
                wired: clock.wired,
            });
    }
}
