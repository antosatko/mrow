//! The generator behind the gameplay's small random sources.

/// Steps the xorshift32 `state` and gives a number, uniform in `0..1`.
pub(crate) fn xorshift(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / (1u32 << 24) as f32
}
