//! BC5 blocks: red and green apart, each as two ends and 3-bit steps between.

use crate::Texels;

pub(crate) fn block(texels: &Texels) -> [u8; 16] {
    let mut out = [0; 16];
    out[..8].copy_from_slice(&channel(texels, 0));
    out[8..].copy_from_slice(&channel(texels, 1));
    out
}

fn channel(texels: &Texels, channel: usize) -> [u8; 8] {
    let values = texels.map(|texel| u32::from(texel[channel]));
    let (low, high) = values
        .iter()
        .fold((255, 0), |(low, high), &v| (v.min(low), v.max(high)));
    let mut bits = u64::from(high) | u64::from(low) << 8;
    if high > low {
        let span = high - low;
        for (i, value) in values.into_iter().enumerate() {
            // Sevenths of the way from the high end to the low one. The ends
            // have the codes 0 and 1, the steps between those after.
            let code = match ((high - value) * 14 + span) / (span * 2) {
                0 => 0,
                7 => 1,
                step => step + 1,
            };
            bits |= u64::from(code) << (16 + 3 * i);
        }
    }
    bits.to_le_bytes()
}
