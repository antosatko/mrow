//! The engineers of the armoured train: from their wagon they get broken ones
//! going again, one at a time, for as long as it is whole. Once the train has
//! given up, the player can take their repair kit from it, wrecked or not.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;

use super::{Kind, Raid, Stage, Wagon, steaming};
use crate::{
    audio::{Sfx, SoundCue},
    bosses::Plated,
    car::Car,
    controls::{ActionInput, InputAction},
    notifications::GameNotice,
    particles::{self, Burst as _},
    ui_stack::UiStack,
    utilities::{Utilities, Utility},
    weapons::ShotRng,
};

/// Seconds a wagon takes them, and the share of its health it then has.
const MENDING: f32 = 40.0;
const MENDED: f32 = 0.4;
/// Sparks a second where they work.
const SPARKS: f32 = 7.0;
/// How near the side of their wagon the car must be (m), and how slow (m/s).
const REACH: f32 = 6.0;
const SLOW: f32 = 4.0;

/// Whether the interact key would take the repair kit.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KitPrompt(pub bool);

/// Works on the broken wagon that has come furthest, or else the nearest.
pub(super) fn mend(
    time: Res<Time>,
    raid: Res<Raid>,
    mut wagons: Query<(Entity, &mut Wagon, &GlobalTransform)>,
    mut rng: ResMut<ShotRng>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
    mut commands: Commands,
) {
    if !(raid.0.as_ref()).is_some_and(|run| run.stage == Stage::Running && run.roused) {
        return;
    }
    let engineers = (wagons.iter())
        .find(|(_, wagon, _)| wagon.kind == Kind::Engineers && !wagon.broken)
        .map(|(_, wagon, _)| wagon.ahead);
    let Some(engineers) = engineers else {
        return;
    };
    let off = |wagon: &Wagon| (wagon.ahead - engineers).abs();
    let next = (wagons.iter())
        .filter(|(_, wagon, _)| wagon.broken)
        .max_by(|(_, a, _), (_, b, _)| {
            (a.mended.total_cmp(&b.mended)).then(off(b).total_cmp(&off(a)))
        })
        .map(|(entity, ..)| entity);
    let Some((entity, mut wagon, place)) = next.and_then(|next| wagons.get_mut(next).ok()) else {
        return;
    };
    let dt = time.delta_secs();
    wagon.mended += dt / MENDING;
    let size = wagon.kind.size();
    if rng.next() < SPARKS * dt {
        let side = if rng.next() < 0.5 { -0.55 } else { 0.55 };
        let along = (rng.next() - 0.5) * 0.7;
        let spot = Vec3::new(side, 0.35 + 0.5 * rng.next(), along) * size;
        let at = place.transform_point(spot);
        commands.burst(move |p| particles::arc_spark(p, at, 0.35));
    }
    if wagon.mended < 1.0 {
        return;
    }
    wagon.broken = false;
    wagon.mended = 0.0;
    let health = wagon.kind.health() * MENDED;
    let mut root = commands.entity(entity);
    root.insert(Plated { health });
    if wagon.kind == Kind::Engine {
        root.insert(steaming());
    }
    cues.write(SoundCue::at(Sfx::PowerUp, place.translation()).gain(1.0));
    notices.write(GameNotice::WagonMended);
    info!("The engineers mended {:?}", wagon.kind);
}

/// Hands the repair kit to a car that stands by the wagon of a beaten train.
#[allow(clippy::too_many_arguments)]
pub(super) fn claim(
    input: ActionInput,
    ui: Res<UiStack>,
    raid: Res<Raid>,
    cars: Query<(&Transform, &LinearVelocity), With<Car>>,
    wagons: Query<(&Wagon, &GlobalTransform)>,
    mut utilities: ResMut<Utilities>,
    mut prompt: ResMut<KitPrompt>,
    mut notices: MessageWriter<GameNotice>,
    mut cues: MessageWriter<SoundCue>,
) {
    let beaten = (raid.0.as_ref()).is_some_and(|run| run.stage == Stage::Won);
    let near = beaten
        && !utilities.owns(Utility::RepairKit)
        && cars.single().is_ok_and(|(car, velocity)| {
            velocity.0.length() < SLOW
                && (wagons.iter())
                    .filter(|(wagon, _)| wagon.kind == Kind::Engineers)
                    .any(|(wagon, place)| {
                        let half = wagon.kind.size() / 2.0;
                        let at = place.affine().inverse().transform_point3(car.translation);
                        let edge = at.clamp(-half, half.with_y(2.0 * half.y));
                        at.distance(edge) < REACH
                    })
        });
    prompt.set_if_neq(KitPrompt(near));
    if !near || !ui.is_empty() || !input.just_pressed(InputAction::Interact) {
        return;
    }
    utilities.add(Utility::RepairKit);
    cues.write(SoundCue::flat(Sfx::Pickup));
    notices.write(GameNotice::RepairKit);
    info!("The engineers' repair kit is taken");
}
