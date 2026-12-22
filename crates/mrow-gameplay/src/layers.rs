//! Physics collision layers. `Ground` is the default layer, so colliders
//! that set none (terrain, Blender-authored meshes) count as ground.

use avian3d::prelude::*;

#[derive(PhysicsLayer, Clone, Copy, Debug, Default)]
pub enum GameLayer {
    /// Terrain and anything solid the wheels drive on.
    #[default]
    Ground,
    Car,
    /// Standing trees and rocks (sensors that only detect the car), solid
    /// roadside railings, parked cars, enemies and rivals.
    Prop,
    /// Knocked-over props: they tumble on the ground and each other but
    /// never touch the car, so a prop is hit only once.
    Debris,
}
