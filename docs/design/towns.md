# Towns (`gameplay/terrain/towns/`)

Whole towns of crooked streets, 400 to 900 buildings each, apart from the
single places of the site map. `tools/city-demo/` is the interactive sketch
the layout comes from (its **Old river city** and **Market town** presets).

## Kinds

The place decides the kind (`settle` in `mod.rs`). A cell first tries
spots 25–70 m from the bank of a big river ([rivers.md](rivers.md)); one
that fits becomes an **old river city** built across that river. A spot fits
only if that one river is the only water within 200 m of it, with at least
250 m of its course there, and the land there stands less than 20 m above
the water, so the river does not run in a gorge. Otherwise the cell looks for
open country away from water for a **market town**.

- River city: low ground (a 3 m rise, as little as 2 m above the sea), tighter
  old-town blocks, and houses a fifth taller. `river.rs` holds the local
  river. The land stands 1.8 m above its surface at the quays and climbs
  from them no steeper than 1 in 4. It is raised or cut to that within
  120 m of the water, and the natural channel is cut back in between the
  embankments. A **quay** street
  (`EdgeKind::Quay`) runs along each bank, and along the rim wherever a lake
  bounds it. Quays have a stone parapet along the top of the embankment,
  laid stretch by stretch along the bank so its pieces meet, and tall houses
  and shops facing them. The street router avoids the water. Each run of
  street from dry ground on one bank to dry ground on the other bank becomes
  one straight stone bridge (a run that comes back to the same bank is
  dropped), the most important streets first and none within
  70 m of another; street left in the water is dropped. Streets are paved
  up to each bridge end, and a bridge reaches only half a metre onto each
  quay, so its railings stay off the quay street. Bridges are spawned by `bridges.rs` like road
  bridges (`Town::bridges_in`), and the parapet leaves a gap for each. Small
  streams in town are kept clear of buildings and bridged too, but get no
  quays.
- Market town: a gentle 18 m rise, a smaller radius, looser blocks, lower
  houses, and a market place up to 9000 m² filled with stalls.
- Both have shops with striped awnings on many old-town and inner ground
  floors.

## Where

`TownMap` looks at one 3 km cell of the world at a time, and about half hold a
town. A cell's answer is worked out once, in a chunk or survey task, and depends
only on the seed and the natural land, never on roads or other sites.
`outline.rs` measures how far dry, moderate land reaches in each direction
(up to 460 m), so a town's outline bends around rivers, lakes, coasts, and
mountains. Where water stops it the rim comes within about 20 m of the bank
and the town's ground drops to the bank over 8 to 18 m past the rim
(`Outline::blend`), not the usual `PAD_BLEND`. `land.rs` smooths the land inside it until it is drivable and
raises a rise under the old town, keeping quays at least as high as the
dry bank; `Town::shape` blends that ground back into
the country outside the rim.

## Layout, in order

1. `main_streets.rs`: cheapest paths over the hill join the market, old
   villages the town grew over, and the ways out, sharing streets where they
   can; a ring closes around the old town.
2. `districts.rs`: old town, inner, or suburb at each point, and the cross
   field: the two directions streets take there, led by main streets and
   slope.
3. `streets.rs`: blocks are cut in two along the field until they suit their
   district; then some streets are closed and the rim is opened to the fields.
4. `houses.rs`: houses line each block's streets. The block nearest the
   middle is the market place, with a fountain, stalls, and a church in its
   yard beside it. Houses in a terrace join only where they line up; at a bend
   they keep apart, so walls never cut through each other.
   `market::parapets` walls the embankments (`River::embankments`).
5. `parks.rs`: two blocks near the middle, on different sides of it, and a few
   others become parks. `gardens.rs`: villas get a fence, wall or hedge of
   their own, a path to the door, and some a drive with a car.
6. `Town::furnish`, once the town stands: `trades.rs` finds houses for the
   shops that serve the player and the town hall, then `streetscape.rs`
   furnishes and paints the streets around them.

`graph.rs` keeps the streets as a planar graph whose faces are the blocks.
After the main streets are laid and again after the last cut, `close_loops`
draws blocks too small to build on, and junctions within 14 m of each other,
into one junction.

## In the world

- A town is a `Site` of kind `Town` in the region of its centre, so roads
  join it like any place. Other sites keep clear of it. Its entrances are the
  last junctions on the straight ways out; past them a way out is only built
  where a road comes in, and `roads/links.rs` sees that nearly all get one.
  Use `TerrainHeight::entrances`, not the `Site` itself, where a site may be
  a town.
- Streets and paving are ground cover (`Town::cover`), with no meshes: the
  asphalt kind, with a `Paving` (`height/cover.rs`) carried in the ground
  tangent instead of a field's rows. Main streets are dark street asphalt,
  side streets and quays cobbles, pavements and squares stone slabs. Every
  value is linear in the distance to its edge over a metre (street,
  pavement, plot, cobbles, a road running in), so with vertices a metre
  apart the shader can cut each edge as a straight line at one half instead
  of blending: the kerb, the paving against grass, and the cobbles, which
  stop at the edge of any asphalt street they join. A road between places
  running in keeps its own asphalt and no pavement crosses it.
- `buildings.rs` merges a chunk's buildings into one collider and one mesh per
  surface (`canvas::Surface`: plaster, brick, tiles, ...), built in the
  chunk's task. See [Buildings](#buildings).
- `on_site` is true on streets, squares, and houses, so the biome's own trees
  grow in gardens beside the planted ones.
- To the guide a town trades as a warehouse (`SiteKind::trades_as`): both
  sell guns and upgrades. Its shop is the market place. The guide follows its streets (`Town::way`).
- The console's `tp town` goes to the nearest one; `tp square`, `park`,
  `gunsmith`, `outfitter` and `garage` to a sight in one (`Town::viewpoint`).

## Buildings

`facades.rs` sizes walls and roofs itself and dresses them with copies of the
parts in `props/town-kit.glb` (`kit.rs`): windows, doors, shopfronts, awnings,
hanging signs, dormers, chimneys, cornices, gutters. Landmarks
(`landmarks.rs`: church, fountain, stalls, quay walls) come from the same
kit. A part's materials name a surface and a role, and the house gives each
role its colour (`canvas::Dress`), so one window serves every house. Chunks
wait for the kit.

Three layers per chunk (`buildings::Layer`): the shell of walls and roofs at
every distance, the modelled parts up to `DRESSED` metres from the chunk's
middle, and flat panels standing in for them beyond. Shops have a ground
floor of `SHOPFRONT` metres. The front door is level with the street, the
stone plinth takes up the slope. Old-town houses may be timber-framed.

## Streets

- `things.rs`: what stands about is a list of fixtures
  ([fixtures.md](fixtures.md)), all knocked over by a car except gate posts,
  bandstands and statues. The `Placer` keeps them off streets, walls,
  crossings, shop bays, and each other.
- Lamps stand along every street, two-armed on main streets. By night
  about half the windows glow and all shop windows (`Surface::Lit`), also from
  afar, houses shine faintly in the light of the streets, and a warm haze
  stands over the rooftops (`shine.rs`).
- Zebra crossings go on the arms of junctions of asphalt streets, with
  bollards at the kerbs; centre lines run between. Paint and garden paths are
  draped over the ground (`paving.rs`) and drawn as far as the modelled parts.
- Grass is mown short in parks, churchyards and round houses (`Town::mown`),
  a grass field of its own beside the wild grass (`grass.rs`).
- Cars park along main streets on both sides, along collectors on one.

## Shops that serve the player

Up to two gunsmiths, outfitters and garages (`houses::Trade`) per town, in
houses on asphalt streets and well apart. Each has a big hanging sign and a
painted bay in its colour: red, blue, green. Stopping in the bay is being at
the shop; what each sells is in [utilities.md](utilities.md).
