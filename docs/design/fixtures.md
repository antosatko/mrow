# Fixtures: road furniture and farm kit

Fixtures (`gameplay/terrain/fixtures.rs`) are props drawn only from models:
electricity poles and their wires, signs and posts at level crossings, lamps, fences and
name boards at railway stations, utility boxes, concrete barriers and tyres
along roads, and tractors, trailers, a silo, a wind pump, a farm stand,
barrels, crates, sacks, gas bottles and generators on farms, and the
landmarks ([landmarks.md](landmarks.md)) with a lodge's fire pit, stumps
and logs, and the ground cover of
[vegetation.md](vegetation.md) and [swamps.md](swamps.md). What each is like
is in `fixtures/kinds.rs`. Each kind
stands only where `assets/props/<name>.glb` exists (variants `<name>-1.glb`,
... as for trees).
Like other props they are placed per chunk as a pure function of the world,
and chunks wait until their models have loaded.

Machines, boxes, barriers, the silo, the wind pump, the stand, the
landmarks and fire pits are
solid: the car stops against them. The smaller of these are sturdy
(`Fixture::sturdiness`): enough weapon damage, or enough momentum of the
car, breaks them into pieces cut from their own model (`shatter.rs`), so the
pieces keep its textures. Until then they hold the car, and breaking one
costs it speed and some durability; `car/contacts.rs` decides in the
collision hook, as for railings, so the car goes through without a jolt.
What other modules build breaks the same way as a `Structure`
(`structures.rs`): the start camp's shed and gateway, ramp trucks and race
gates. The rest are standing props (`PropKind::Fixture`) that the car or a
weapon knocks over, as [terrain.md](terrain.md) describes. A fixture's
collider is the box around its model; a pole's or a lamp's is a cylinder
round its shaft.

## Where they stand (`fixtures/place.rs`)

- **Poles** (`roads/poles.rs`): every road between places carries a line
  of poles on its right-hand verge, 6 m from the middle, one every 48 m, so
  lines run from place to place. A road that starts or ends on an earlier
  road's trunk takes that road's side, so its line carries on the trunk's.
  A pole keeps off bridges, mountain tracks, places, water, other roads,
  canal banks, lay-bys, ramp trucks, and ground more than 2.5 m above or
  below the road; it moves up to 12 m along the road to find a spot. Wires
  span over one missing pole if the span stays under 100 m, and runs of
  fewer than three poles are left out. Every sixth pole has a utility box
  at its foot. `fixtures/wires.rs` hangs three sagging wires from each
  pole's cross-arm to the next pole's, one mesh per span. A knocked-over
  pole falls about its base like a tree and drags its wires down with it
  (`drag_wires`); they hang slack, rest on the ground, and fade with it.
- **Railway stations**: along the far edge of both platforms a fence in 4 m
  lengths, open where the building stands, lamps every 20 m clear of the
  canopy, and two name boards a side.
- **Farms**: a fixed kit in the farm's own frame (`FARM_KIT`), in the yard
  between the road and the buildings of `places/layout.rs`.
- **Towns**: street furniture, parked cars, garden fences and park pieces,
  listed by the town itself (`Town::things_in`, [towns.md](towns.md#streets)).
- **Rest sites**: two pairs of concrete barriers between the parking and the
  tables, and a barrel as a bin.

## Models

`tools/blender_farm.py` and `tools/blender_landmarks.py` model the farm
machines, smaller farm structures and landmarks from scratch, with CC0 textures.
`tools/blender_street.py` models what stands in towns, and
`tools/blender_wayside.py` what lines the sea road ([spires.md](spires.md)).
The latter's looks are all in baked textures, with no vertex colours.
`tools/blender_props.py` builds the other fixtures from Poly Haven scans
(sources in `assets/props/CREDITS.md`): it joins, decimates (800 to 6000
triangles), turns, stands on the origin, scales to size and caps textures at
512 or 1024 px. Both pole models must keep their insulators where
`fixtures/wires.rs` (`ATTACH`) hangs the wires.
