//! The order see-through layers are drawn in, as `depth_bias` for their
//! materials. Bevy sorts see-through meshes by the distance of their middles,
//! which says nothing for a mesh as large as the sea or one that surrounds the
//! camera. It also notes where a middle is only when the mesh or its material
//! changes, not when it moves, so moving a mesh does not reorder it. These are
//! far larger than any distance in the world; all else has none and sorts
//! by distance between `RIVERS` and `MIST`.

pub(crate) const CLOUDS: f32 = -300_000.0;
pub(crate) const SEA: f32 = -200_000.0;
pub(crate) const RIVERS: f32 = -100_000.0;
/// The mist of the Spires, over falls and water.
pub(crate) const MIST: f32 = 100_000.0;
/// The fog on the swamps' pools.
pub(crate) const GROUND_FOG: f32 = 200_000.0;
/// The swamps' ghost, which shines through their fog.
pub(crate) const GHOST: f32 = 250_000.0;
/// Smoke, fire, spray and fireflies, which sort among each other.
pub(crate) const PARTICLES: f32 = 300_000.0;
/// Falls in a small box about the camera, nearer than nearly all else.
pub(crate) const RAIN: f32 = 400_000.0;
