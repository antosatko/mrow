# Towns (`gameplay/terrain/towns/`)

Whole towns of crooked streets, 400 to 900 buildings each, apart from the
single places of the site map. `tools/city-demo/` is the interactive sketch
the layout comes from (its **Old river city** and **Market town** presets).

## Kinds

The place decides the kind (`TownKind::for_outline`): where water stops at
least 30% of the outline the town is an **old river city**, otherwise a
**market town**.

- River city: low ground (an 8 m rise), tighter old-town blocks, houses a
  fifth taller, and a **quay** street (`EdgeKind::Quay`) on the rim wherever
  water bounds it, with a stone parapet on its water side and tall rows of
  houses facing it (`districts.rs` builds up to the quays).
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
   middle is the market place, with a fountain, stalls, and a church beside
it. `houses::parapets` walls the quays.

`graph.rs` keeps the streets as a planar graph whose faces are the blocks.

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
  side streets and quays cobbles, pavements and squares stone slabs. The
  pavement value is the linear distance from the street's edge, so the
  shader draws a straight kerb where it is one half. A road between places
  running in keeps its own asphalt and no pavement crosses it.
- `buildings.rs` merges a chunk's buildings into one vertex-coloured mesh and
  one collider (marked `Structure`), built in the chunk's task.
- `on_site` is true on streets, squares, and houses, so the biome's own trees
  grow in gardens beside the planted ones.
- To the guide a town trades as a warehouse (`SiteKind::trades_as`): both
  sell guns and upgrades. Its shop is the market place. The guide follows its streets (`Town::way`).
- The console's `tp town` goes to the nearest one.
