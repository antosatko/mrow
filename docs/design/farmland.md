# Farmland

Farmland is a biome (`terrain/biome.rs`) that takes over wide regions of
gentle inland country, about 30% of it, short of the coast, the mountains
and dry land. `tp farmland` goes to the nearest. Everything in it is a pure
function of the seed and the point, so roads, chunks and tiles agree
without passing anything on.

## Layout (`terrain/farmland.rs`)

A bent lattice, turned a different way in every world, places long grassy
hills every 360 m and lower ones across them every 520 m, some of which are
missing. Erosion is mostly off there, so grass covers the hills. Each patch
between hills holds two fields side by side with a grass margin between
them. Per field it picks wheat, greens, stubble or bare furrows, and which
way the rows run; per patch, what lines its roads: nothing, a fence, trees
or a canal.

`TerrainHeight::field` thins a field out near roads, water, places and the
edge of the biome. Trees and rocks keep off fields.

## Ground and crops

Field soil is the ground kind `SOIL` (Poly Haven's `farm_soil`). The mesh
tangent carries a field's row direction (x, z), crop (y) and soil weight
(w). `ground.wesl` draws the furrows, the tractor's wheel tracks, and each
crop's colour over the soil, so fields keep their look past the distance
blades are drawn to. Keep those colours (`CROPS`) in step with the blades.

Near the car, wheat and greens stand as further bevy_grass fields on the
chunk (`grass.rs`). They reach less far than grass because all plants of all
fields share bevy_grass's 256 entries.

Bare fields hold things (`furnishings.rs`), one kind to a field: stubble has
round bales or haystacks, bare furrows potato piles or haystacks, and some
nothing. They lie at strayed points of a 21 m grid on the lattice, kept where
the field has full cover.

## Along the roads (`terrain/roads/`)

- **Canals** (`canal.rs`): `RoadPoint::canal` says how much canal runs on
  which side. `Canal::shape` levels a bench at the road's height and digs
  the channel into it. Canals taper off before hills, grades over about 4%,
  bridges, places, water, and any road or track that crosses them: the
  channel gets shallower first and the banks after it. Forks and places can
  still cut a bank, so `channel.rs` checks each stretch against the finished
  ground and fills it only if the banks stand above the water all along and
  the ground closes both ends; otherwise it is a dry ditch. Chunks draw the
  water with their rivers (`rivers/water.rs`).
- **Trees** (`roadside.rs`): a line on each side, one tree every 12 m, all of
  one kind per patch.
- **Fences** (`roadside.rs`): on both sides, just short of the fields, with
  gaps at other roads and tracks. Fences, trees and electricity poles all
  keep 9 m from the middle of a railway (`RAILWAY`).
- **Dirt tracks** (`track.rs`): where a road crosses the line between two
  fields, or a hill's crest, a track (`RoadPoint::track` 1) leaves it both
  ways along that line for up to 320 m, or to the next road. A tile in
  farmland therefore looks at roads up to `track::REACH` beyond its edge.
  The guide does not use these tracks.

The map export draws fields by crop, canals blue and tracks brown.
