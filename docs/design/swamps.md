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
radius (`Pool`), unless a river or lake is there. Its level is just under the
lowest ground on and around its shore, and pools that overlap share the lowest
level. The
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
  looks follow the living trees' in `PropAssets` (`props/dead_tree.glb`
  and its variants, or primitives, see `assets/worlds/README.md`).
- **Reeds** (`PropKind::Reeds`, looks in `breakables.rs`): clumps of blades
  and cattails at the water's edge, in the shallows or just above them.
  The car breaks them into a few stalks for almost no speed.
- **Marsh cover** (`terrain/marsh_cover.rs`): one try per 2.3 m cell within
  24 m of a pool, thickest by the water and in patches. Lily pads float on
  the deeper parts, more reeds stand in the shallows, and sedge, ferns, weeds,
  marsh plants, a few rotten logs and what glows grow on mounds and banks.
  All but the reeds are fixtures ([fixtures.md](fixtures.md)) drawn only near
  the camera; each kind stands only where its model exists.
- **Glowing plants** (`terrain/glow.rs`): mushrooms and plants whose caps and
  flowers shine of themselves, faintly by day. By night five real lights without shadows pass
  between those nearest the camera, and light the ground fog as `MistLamp`s.
  `tune plant-light` sets their strength.
- **Rain on the water** (`sea.wesl`): rings spread from raindrops on all
  water within 45 m, more of them the harder it rains.
- **Mist** (`environment/air.rs`): `LandMist` eases over 4 s toward the
  share of swamp under the car and adds a pale grey-green fog on top of
  the weather's, dimmed under clouds. It is distance fog, so it thickens
  the air rather than lying on the ground.
- **Ground fog** (`environment/ground_fog.rs`): lies on the marsh pools near
  the camera, thick by night, thin by day and in rain. A full-screen pass
  walks each line of sight through it against the depth prepass, only over the
  pools it crosses, and the 12 `MistLamp`s that show most light it from within:
  the lights of fireflies and glowing plants carry one each. The moon, and faintly the sun, falls into
  it in slanting beams: noise carried along its light, cut by one look at its
  shadow map per step, so trees break them. On light settings
  (`GraphicsSettings::fog_banks`) there is none. `tune` lists `ground-fog`, `ground-fog-glow` and
  `moonbeams`.

## Fireflies (`gameplay/fireflies.rs`)

From dusk to dawn, in every mode, fireflies drift over the pools, reeds and
banks, fewer in rain. They live in clumps of 16 m (`fireflies/haunts.rs`),
worked out off the main thread for the land within 120 m of the eye; by day
and outside swamps there are none and nothing runs.

- Each wanders about its home, and blinks in its own time. Most are
  amber, many green, a few pale blue or silver; each clump leans to amber or
  green, and its light is the mix of its flies'. It sees the car's
  path 0.8 s ahead, moves out of it, and drifts back afterwards; none comes
  nearer to the car's middle than `SHELL`.
- They are drawn as `Glint`s of the particle sheet ([particles.md](particles.md)),
  in its one draw call. Each is also mirrored: a `Mirror` quad lies on the
  water where the eye would see it, and the depth test hides it wherever
  ground lies above the water.
- Six real lights without shadows (`fireflies/lights.rs`) light ground, water
  and reeds: four pass between the clumps nearest the camera, two belong to
  the gathering. They light up the ground fog; where that is not drawn, each
  has a wide, faint glint about it instead, as strong as the air is thick.
- A `Swarm`'s flies are placed relative to its anchor, so a swarm whose anchor
  moves takes them along.

### The gathering (`fireflies/gathering.rs`)

Some nights, in Adventure, a dense swarm hangs over one spot, with a
thin plume rising from it that shows over banks and bushes, and strays
drifting to it from up to 75 m around. Every square of 1024 m with a fitting
spot has a 45% chance each night, set by the world's seed and the night, so it
is there before the player comes. They draw together as the last daylight goes
and part at dawn; rain does not keep them away. Nothing else points to it.

`release()` scatters a gathering for good (`fireflies/parting.rs`): from the
middle outward they fly off to all sides and up and go out within 14 s. None
gather at that spot again on this drive, nor within 700 m of it that night,
unless `call()` brings them.

A spot is wet mud at the edge of a marsh pool or on a bank in it, off the
road, with land about it that is nearly flat, has no deep water and no site
for `ROOM` (32 m). Of up to 48, the one nearest a road that
has a clear view of the plume over the land (trees aside) is taken.

The `Gathering` resource tells where it is: `spot()` is the mud under the
swarm while any are there, `drawn()` how far they have come together, and
`call()` has them gather near a point. Scripts find it as `fireflies` in
`mrow.state`. The console's `fireflies` brings one about near the car, at once
by night (`hour 23`), else at nightfall. `tune` lists `fireflies`,
`firefly-light`, `firefly-mirror` and `firefly-mist`.
