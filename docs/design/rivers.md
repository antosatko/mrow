# Rivers and lakes

`gameplay/terrain/rivers/`. The whole world has one drainage: rain runs down
the land to the sea, gathers into rivers on the way, and fills hollows to
lakes. Any part of it can be worked out alone and agrees with the rest, so
chunks need no neighbours and rivers have no seams. Each step below is cached
per 1 km tile (or per hollow) in a `OnceMap` and asks only the steps above it.

## Which way water runs (`drainage.rs`)

The broad land (`TerrainHeight::drained`: no erosion, no small bumps) is
sampled on a 16 m lattice. A cell drains to its lowest neighbour; the cells
that drain to one lowest point are a basin. A basin overflows over the pass on
its lowest way to the sea. After Cordonnier, Bovy and Braun (2019,
doi 10.5194/esurf-7-549-2019) those ways are a minimum spanning forest of the
basins, rooted in the sea. Heights are all distinct, so there is only one
such forest, and a Prim search from any one basin finds that basin's own way
out in it. That is why no tile has to know what another decided. A tree has
no loops, and rivers that meet stay one river.

The start counts as a hill, so rivers go round it.

## Lakes and cuts (`levels.rs`, `lake.rs`)

A hollow wide enough holds a lake to just under its pass; smaller ones do
now and then, and often in the hills, where streams run from one mountain
lake down to the next. Any other is drained by a cut through the pass, at most
`DEEPEST_CUT` deep. A lake's shore is the land's own contour at its level,
kept as a field of distances so any point finds how far it is from the water.

## How much water (`runoff.rs`)

Rain falls on every 64 m square, more where the land is moist and most on
high ground, so that streams spring in the hills. Most lakes also feed the
stream that leaves them (`LevelMap::feeds`), so they spill on toward the sea
however little rain they get. All of it is followed down the drainage. What passes a cell is its catchment. Rain counts
less after 2.8 km and not at all after 4 km along its way, which bounds how
far a tile has to look.

## The rivers (`course.rs`)

A stream starts where the catchment passes `SPRING`; its width grows with the
root of the catchment (hydraulic geometry). Rivers past `BIG_WIDTH` are big:
river cities stand only on them. The course is the drainage's with its corners
averaged away, more for wide rivers. On level land it swings by a drift that
depends on the place and the width, so rivers still meet where they did.

The water's height at a cell is what its ground gives it, averaged a little
way downstream and sunk deeper for greater rivers, or the height of any water
further down, whichever is higher. So water never runs uphill, and it backs
up behind whatever holds it. A hollow that floods that way becomes a lake.

## Sampling (`sample.rs`)

`WaterSample` says what the water near a point does there: the valley it
carves (bank, flood plain, rising sides, all wider for greater rivers), the
levee that holds it, its surface, its current, and how white it is. Waters
near one another are blended by how close each is, so confluences and mouths
have no steps. Roads, railways, towns, sites, plants and cars all ask this.

## Surface (`water.rs`, `environment/sea.wesl`)

Each chunk draws one sheet on a 2 m grid at the height `WaterSample` gives,
which is also where cars float. The vertices carry the current and the white
water. The sea's shader draws inland water without swells, carries its
ripples along with the current in two alternating phases, and breaks rapids
into foam.

## In play

- A current carries cars along (`WaterLine::current`, [driving.md](driving.md)).
- `TerrainHeight::shore` says what a stretch of shore is like: stony where the
  water rushes and in patches elsewhere, or overgrown. Grass grows down to a
  ragged strand of mud, or of rock and gravel where it is stony
  (`height/cover.rs`); tall sedge stands on overgrown stretches (`grass.rs`),
  with more scrub, ferns and weeds; stones lie on stony ones (`shores.rs`).
- Willows stand in groves around lakes, hardly ever by rivers ([vegetation.md](vegetation.md)).
- Reeds stand in patches along lakes and slow rivers (`terrain/shores.rs`).
- Swamps have marsh pools of their own, clear of rivers ([swamps.md](swamps.md)).
- `tp river`, `tp bigriver` and `tp lake` go to the nearest.
