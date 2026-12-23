//! Rock given as a solid instead of a height field, so that it can overhang:
//! the noise it is weathered with and the mesher that gives it a surface.
//! The Spires (`spires/`) and the Reefs (`reefs/`) each shape their own.

pub(super) mod noise;
pub(super) mod surface;
