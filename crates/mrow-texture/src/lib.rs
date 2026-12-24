//! Compresses RGBA8 textures into the block formats graphics cards read
//! directly, at a quarter of the memory: BC7 for colour and other channels
//! that vary together, BC5 for the X and Y of normal maps.

mod bc5;
mod bc7;

/// The 16 RGBA texels of a 4 x 4 block, row by row.
type Texels = [[u8; 4]; 16];

/// What a texture is compressed to; both take 16 bytes a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Codec {
    /// All four channels.
    Bc7,
    /// Red and green alone.
    Bc5,
}

/// Compresses one level of a texture. Blocks that reach over the edge, as
/// those of the smallest mipmaps do, repeat the last texels.
pub fn compress(codec: Codec, rgba: &[u8], width: usize, height: usize) -> Vec<u8> {
    assert_eq!(rgba.len(), width * height * 4, "not one RGBA8 level");
    let mut out = Vec::with_capacity(width.div_ceil(4) * height.div_ceil(4) * 16);
    for top in (0..height).step_by(4) {
        for left in (0..width).step_by(4) {
            let texels: Texels = std::array::from_fn(|i| {
                let x = (left + i % 4).min(width - 1);
                let y = (top + i / 4).min(height - 1);
                let at = (y * width + x) * 4;
                [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
            });
            out.extend(match codec {
                Codec::Bc7 => bc7::block(&texels),
                Codec::Bc5 => bc5::block(&texels),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests;
