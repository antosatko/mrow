//! The engines of the ships among the Spires: the recorded diesel of the
//! trains, run slowly, so that it throbs over the water.

use super::*;
use crate::ships::{Ship, Trained, Wrecked};

/// Distance (m) of full volume, of ships that lie off the pier with steam up
/// and of moored ones.
const UNDER_WAY: f32 = 110.0;
const MOORED: f32 = 25.0;
/// How many times that away they are no longer worked out.
const EARSHOT: f32 = 6.0;

#[derive(Component)]
pub(in crate::audio) struct ShipEngine {
    /// Its loudness, and the distance (m) beyond which it is not played.
    level: f32,
    earshot: f32,
}

pub(in crate::audio) fn start_ships(
    mut commands: Commands,
    ships: Query<(Entity, &Ship, Has<Trained>), (Without<HasEngine>, Without<Wrecked>)>,
    loops: Res<EngineLoops>,
    mut sounds: ResMut<Assets<EngineSound>>,
) {
    let Some(layers) = loops.of(&DIESEL) else {
        return;
    };
    for (entity, ship, off_the_pier) in &ships {
        // A big ship's is large and slow. No two gunboats run quite alike.
        let (rev, level) = match ship {
            Ship::Masaryk => (0.6, 1.4),
            Ship::Monitor => (0.56, 1.4),
            Ship::Omd(number) => (0.68 + 0.06 * f32::from(*number), 0.8),
        };
        let (load, reach, share) = if off_the_pier {
            (0.6, UNDER_WAY, 1.0)
        } else {
            (0.1, MOORED, 0.8)
        };
        let (engine, sound) = Engine::new(DIESEL, layers, entity.index_u32());
        engine.dials.set(Demand {
            rev,
            load,
            wear: 0.0,
        });
        let sound = sounds.add(sound);
        commands.entity(entity).insert(HasEngine);
        commands.spawn((
            mounted(engine, sound, reach, entity),
            ShipEngine {
                level: level * share,
                earshot: reach * EARSHOT,
            },
        ));
    }
}

pub(in crate::audio) fn drive_ships(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    mut engines: Query<(
        &ShipEngine,
        &GlobalTransform,
        &mut Engine,
        &mut SpatialAudioSink,
    )>,
) {
    for (ship, place, mut engine, mut sink) in &mut engines {
        let near = away(&ears, place) < ship.earshot;
        engine.apply(&mut *sink, ship.level, near, mix.loops(), &mix);
    }
}
