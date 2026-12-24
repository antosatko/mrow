//! Guards the bit layout, which the graphics card would misread in silence.

use crate::{Codec, compress};

/// Reads mode 6 blocks back the way the format defines them.
fn bc7_texel(block: &[u8], i: usize) -> [u8; 4] {
    let bits = u128::from_le_bytes(block.try_into().unwrap());
    let take = |at: usize, width: usize| (bits >> at) as u32 & ((1 << width) - 1);
    assert_eq!(take(0, 7), 64, "mode 6");
    let step = if i == 0 {
        take(65, 3)
    } else {
        take(64 + 4 * i, 4)
    };
    let weight = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64][step as usize];
    std::array::from_fn(|c| {
        let end = |e: usize| take(7 + 14 * c + 7 * e, 7) << 1 | take(63 + e, 1);
        ((end(0) * (64 - weight) + end(1) * weight + 32) >> 6) as u8
    })
}

#[test]
fn blocks_read_back() {
    // A ramp in every channel, falling so that the ends must swap.
    let rgba: Vec<u8> = (0..16u8)
        .flat_map(|i| [250 - i * 10, 200 - i * 5, 40 + i * 3, 255])
        .collect();
    let bc7 = compress(Codec::Bc7, &rgba, 4, 4);
    let bc5 = compress(Codec::Bc5, &rgba, 4, 4);
    for (i, texel) in rgba.chunks(4).enumerate() {
        let shown = bc7_texel(&bc7, i);
        assert_eq!(shown[3], 255);
        for c in 0..3 {
            assert!(shown[c].abs_diff(texel[c]) <= 5, "{shown:?} for {texel:?}");
        }
        for c in 0..2 {
            let bits = u64::from_le_bytes(bc5[c * 8..][..8].try_into().unwrap());
            let (high, low) = (bits & 255, bits >> 8 & 255);
            let shown = match bits >> (16 + 3 * i) & 7 {
                0 => high,
                1 => low,
                code => ((8 - code) * high + (code - 1) * low) / 7,
            };
            assert!((shown as u8).abs_diff(texel[c]) <= 12);
        }
    }
}
