//! The clocks in the gables of railway stations: they show the hour, and
//! break when shot. A broken one hangs there until the next day
//! (`Visits::stopped`); what breaking it calls up is `railways/armoured.rs`.

use avian3d::prelude::*;
use bevy::{
    gltf::GltfAssetLabel,
    prelude::*,
    world_serialization::{WorldAssetRoot, WorldInstanceReady},
};
use std::f32::consts::TAU;

use crate::{
    audio::{Sfx, SoundCue},
    bosses::{Plated, PlatedDamage},
    layers::GameLayer,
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
}

/// A clock whose model is yet to be hung.
#[derive(Component)]
pub(super) struct Unhung {
    broken: bool,
}

/// A hand, and how many times it goes round in a day.
#[derive(Component)]
pub(super) struct Hand(f32);

/// The player has just broken the clock of this station.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct ClockBroken(pub RailStop);

/// What a station is remembered by.
fn key(stop: &RailStop) -> IVec2 {
    stop.middle.xz().round().as_ivec2()
}

/// Hangs the clock of the station `stop`, placed at `place` in `chunk`.
pub(super) fn hang(
    commands: &mut Commands,
    chunk: Entity,
    place: Transform,
    stop: RailStop,
    (visits, weather): (&Visits, &Weather),
) {
    let broken = visits.stopped(key(&stop), weather.today());
    let mut clock = commands.spawn((
        Name::new("Station clock"),
        Unhung { broken },
        place.mul_transform(Transform::from_translation(GABLE)),
        Visibility::default(),
        ChildOf(chunk),
    ));
    if !broken {
        clock.insert((
            StationClock { stop },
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
        commands
            .spawn((
                WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(file))),
                Transform::default(),
                ChildOf(entity),
            ))
            .observe(fit_hands);
    }
}

fn fit_hands(
    ready: On<WorldInstanceReady>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut commands: Commands,
) {
    for part in children.iter_descendants(ready.entity) {
        let turns = match names.get(part).map(Name::as_str) {
            Ok("1-hour") => 2.0,
            Ok("2-minute") => 24.0,
            _ => continue,
        };
        commands.entity(part).insert(Hand(turns));
    }
}

/// Shows the hour. The faces look along -Z, so clockwise is about +Z.
pub(super) fn tell(weather: Res<Weather>, mut hands: Query<(&Hand, &mut Transform)>) {
    let day = weather.hour() / 24.0;
    for (hand, mut place) in &mut hands {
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
            .insert(Unhung { broken: true });
    }
}
