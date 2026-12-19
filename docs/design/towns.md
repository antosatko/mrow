# Towns (`gameplay/terrain/towns/`)

Whole towns of crooked streets over a hill, 500 to 800 houses each, apart
from the single places of the site map. `tools/city-demo/` is
the interactive sketch the layout comes from (its **Old river city** and **Market town** presets).

## Where

`TownMap` looks at one 3 km cell of the world at a time, and about half hold a
town. A cell's answer is worked out once, in a chunk or survey task, and depends
only on the seed and the natural land, never on roads or other sites.
`outline.rs` measures how far dry, moderate land reaches in each direction
(up to 460 m), so a town's outline bends around rivers, lakes, coasts, and
mountains. `land.rs` smooths the land inside it until it is drivable and
raises a hill under the old town; `Town::shape` blends that ground back into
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
   middle is the market place, with a church beside it.

`graph.rs` keeps the streets as a planar graph whose faces are the blocks.

## In the world

- A town is a `Site` of kind `Town` in the region of its centre, so roads
  join it like any place. Other sites keep clear of it. Its entrances are the
  last junctions on the straight ways out; past them a way out is only built
  where a road comes in, and `roads/links.rs` sees that nearly all get one.
  Use `TerrainHeight::entrances`, not the `Site` itself, where a site may be
  a town.
- Streets and paving are ground cover (`Town::cover`), with no meshes.
- `buildings.rs` merges a chunk's buildings into one vertex-coloured mesh and
  one collider (marked `Structure`), built in the chunk's task.
- `on_site` is true on streets, squares, and houses, so the biome's own trees
  grow in gardens beside the planted ones.
- To the guide a town trades as a warehouse (`SiteKind::trades_as`): both
  sell guns and upgrades. Its shop is the market place. The guide follows its streets (`Town::way`).
- The console's `tp town` goes to the nearest one.
