//! The engine of the swamps' ghost car, worked by whoever moves the ghost
//! through its `GhostMotor`.

use super::*;

/// Distance (m) of full volume, and beyond which it is not worked out.
const EARSHOT: (f32, f32) = (18.0, 220.0);
const LEVEL: f32 = 0.85;

/// Put on the ghost, it gives it an engine to be heard.
#[derive(Component, Clone, Copy, Debug)]
pub struct GhostMotor {
    /// Share of top speed.
    pub speed: f32,
    /// 0 to 1.
    pub throttle: f32,
    /// How broken it is, 0 to 1: it misses beats.
    pub wear: f32,
    /// Stalled, it is silent.
    pub running: bool,
}

#[derive(Component)]
pub(in crate::audio) struct GhostEngine;

pub(in crate::audio) fn start_ghosts(
    mut commands: Commands,
    ghosts: Query<Entity, (With<GhostMotor>, Without<HasEngine>)>,
    loops: Res<EngineLoops>,
    mut sounds: ResMut<Assets<EngineSound>>,
) {
    let Some(layers) = loops.of(&GHOST) else {
        return;
    };
    for ghost in &ghosts {
        let (engine, sound) = Engine::new(GHOST, layers, ghost.index_u32());
        let sound = sounds.add(sound);
        commands.entity(ghost).insert(HasEngine);
        commands.spawn((mounted(engine, sound, EARSHOT.0, ghost), GhostEngine));
    }
}

pub(in crate::audio) fn drive_ghosts(
    mix: Mix,
    ears: Query<&GlobalTransform, With<SpatialListener>>,
    ghosts: Query<&GhostMotor>,
    mut engines: Query<
        (
            &ChildOf,
            &GlobalTransform,
            &mut Engine,
            &mut SpatialAudioSink,
        ),
        With<GhostEngine>,
    >,
) {
    for (parent, place, mut engine, mut sink) in &mut engines {
        let Ok(motor) = ghosts.get(parent.parent()) else {
            continue;
        };
        let effort = Effort {
            speed: motor.speed,
            throttle: motor.throttle.clamp(0.0, 1.0),
            free: false,
        };
        let dt = if mix.paused() { 0.0 } else { mix.dt() };
        let idle = engine.idle;
        let (demand, _) = engine.gearbox.step(effort, idle, dt);
        engine.dials.set(Demand {
            wear: motor.wear,
            ..demand
        });
        let level = if motor.running { LEVEL } else { 0.0 };
        let near = away(&ears, place) < EARSHOT.1;
        engine.apply(&mut *sink, level, near, mix.loops(), &mix);
    }
}
