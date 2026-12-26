//! Who is after the player, and which raiders near them have not noticed them
//! yet, for the HUD's compass.

use bevy::prelude::*;
use mrow_core::state::AppState;

use crate::{GameplaySet, car::Car, enemies::Enemy, hunters::Hunter, mode::with_enemies};

/// How near a raider that does not hunt the player is told of, in metres.
const NOTICED: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    pub at: Vec3,
    /// It is after the player, rather than unaware of them.
    pub hunting: bool,
}

/// In no order.
#[derive(Resource, Debug, Default)]
pub struct Threats(pub Vec<Threat>);

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Threats>()
        .add_systems(OnEnter(AppState::InGame), |mut threats: ResMut<Threats>| {
            threats.0.clear()
        })
        .add_systems(
            Update,
            find_threats
                .in_set(GameplaySet::Simulation)
                .run_if(with_enemies)
                .run_if(in_state(AppState::InGame)),
        );
}

fn find_threats(
    cars: Query<&Transform, With<Car>>,
    raiders: Query<(&Enemy, &Transform), Without<Car>>,
    hunters: Query<(&Hunter, &Transform), Without<Car>>,
    mut threats: ResMut<Threats>,
) {
    let Ok(car) = cars.single() else {
        return;
    };
    let raiders = raiders.iter().map(|(raider, place)| Threat {
        at: place.translation,
        hunting: raider.hunting(),
    });
    let raiders =
        raiders.filter(|raider| raider.hunting || raider.at.distance(car.translation) < NOTICED);
    // On the ground, one that has not found the player keeps its surprise.
    let hunters = (hunters.iter())
        .filter(|(hunter, _)| !hunter.friend && (hunter.fighting || hunter.flies()))
        .map(|(hunter, place)| Threat {
            at: place.translation,
            hunting: hunter.fighting,
        });
    let found: Vec<_> = raiders.chain(hunters).collect();
    if threats.0 != found {
        threats.0 = found;
    }
}
