# Landmarks

`gameplay/terrain/landmarks.rs` places rare landmarks, each kind on its own
grid of cells holding at most one, picked once per cell from the seed and
cached; a landmark keeps far enough inside its cell that a point only looks
at its own. Trees, bushes and rocks keep off each one's clearing
(`LandmarkMap::clear`). None stands within 80 m of the start, on roads,
sites, fields or by water.

- **Forest lodge** (450 m cells): in open land in the inside corner of a
  wood (woods on three to five neighbouring sides of eight, in one run), the
  door facing the open side; a fire pit, stumps and two fallen trunks in the
  yard.
- **Radio mast** (1100 m cells): on the highest point of the cell, if it
  stands clearly above the land 160 m around.
- **Hunting stand** (220 m cells): at a wood's edge, its front to open land
  and the wood behind.
- **Fire lookout** (900 m cells): on a wooded hilltop below the tree line.

Each stands at the lowest ground under its footprint, a little sunk, and
only where the ground is even enough. They are solid fixtures
([fixtures.md](fixtures.md)), drawn only where their models exist;
`tools/blender_props.py` builds them from CC0 downloads. `tp lodge`, `tp
mast`, `tp stand` and `tp lookout` go to the nearest one.
