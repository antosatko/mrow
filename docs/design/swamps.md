# Swamps

## Where they are (`gameplay/terrain/biome.rs`)

The Swamp biome takes over some very wet, low inland country (typically
17 to 21 m above the sea) short of the hills, where a 2.4 km region noise
allows it. It
covers about 4% of the map (a little over 5% of the land) and is nearly
flat, with dark, sodden ground colours, few stones, and a high `mud` share
([terrain.md](terrain.md), ground kinds). `tp swamp` goes to the nearest.

## Marsh pools (`gameplay/terrain/rivers/marsh.rs`)

Every 128 m cell where the Swamp biome holds has a likely pool of 20 to 64 m
radius, placed per river tile and settled with the rivers as a `Lake` with
`marsh` set. Its level comes from `lake_at` (just under the lowest ground on
and around its shore), and pools that overlap share the lowest level. The
floor lies 0.3 to 0.8 m under the water, with mounds and tussocks standing
out of it, and rises just above the water at the shore. Mud covers the
floor and the ground up to just above the water; the mounds' tops stay
grassy, and pools have no gravel. Roads do not keep clear of pools as they
do of lakes (`WaterSample::lake` leaves pools out): they cross them on their
own banks. About a third of a swamp lies under pool water.

## How a swamp looks

- **Water**: pool vertices carry murk in their colour's green channel
  (`rivers/water.rs`), and the water shader (`sea.wesl`) gives murky water
  a brown, peaty absorption that hides the floor within half a metre, a
  calmer surface, and no foam.
- **Dead trees** (`terrain/swamp.rs`): bare, leaning trunks on mounds and
  banks out of the water near pools. They are trees with `DEAD` set in
  their variant, so they topple, burn and get imposters as trees do; their
  looks follow the living trees' in `PropAssets` (primitives, or
  `props/dead_tree.glb` and its variants, see `assets/worlds/README.md`).
- **Reeds** (`PropKind::Reeds`, looks in `breakables.rs`): clumps of blades
  and cattails at the water's edge, in the shallows or just above them.
  The car breaks them into a few stalks for almost no speed.
- **Mist** (`environment/air.rs`): `SwampMist` eases over 4 s toward the
  share of swamp under the car and adds a pale grey-green fog on top of
  the weather's, dimmed under clouds. It is distance fog, so it thickens
  the air rather than lying on the ground.
