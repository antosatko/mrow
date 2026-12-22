# Terrain

## Height field (`gameplay/terrain/height.rs`)

`TerrainHeight` is a pure function of the world seed. The broad shape is
continental fBm with a step at the coast (so lowlands stand clear of the
sea), hills, and mountain ranges masked to high continents (`ranges`): a
broad, round-crested main ridge whose height rises and falls along its
length into summits and saddles (so ridge lines that close on themselves
read as chains of peaks, not crater walls), with spurs branching from it. River valleys
and lake basins are cut into it, then the erosion filter (`erosion.rs`)
works over the result, then fine detail, shore cliffs, and fjords are added,
and the water's channels and shores are applied once more so they stay
exact. Within 30 m of
the origin the ground is flat (blending out over 50 m) so a new game starts
on level ground. `TerrainHeight::ground` gives each point weights for eight
ground kinds (`height/cover.rs`) from the biome, height, and slope: sand near the sea, grass
with dirt on moderate slopes and dry patches, rock on steep slopes, snow high
up, asphalt on roads, field soil in farmland, and mud on flat ground in
damp hollows (as much as the biome's `mud`) and a few metres back from
rivers and lakes (`tp mud` goes to the nearest), plus a grass tint from the biome. How each kind drives:
[driving.md](driving.md) (Footing).

## Erosion (`gameplay/terrain/erosion.rs`)

A pointwise erosion filter after Rune Skovbo Johansen's approach (an
independent implementation): each octave blends jittered cells of stripes
that run downhill, cutting gullies whose depth grows with slope, and bends
the slope it passes to the next, finer octave so gullies branch. Ridges
between gullies rise as much as gullies cut (except out of the sea), so
the filter keeps the average height and fading it out along water leaves
no moat. The finest octave cuts a third as deep, so slopes stay drivable at
speed. Because it
needs only the point and the broad slope there, chunks still generate
independently. It works on the surface with valleys already cut, so gullies
run down valley sides into rivers and lakes; it fades out only at the
water's edge and toward the sea.

## Rivers and lakes (`gameplay/terrain/rivers/`)

Each 1 km tile has up to two springs on high ground (some in a small tarn).
Most 4 km tiles also have one **big river**: the longest of the rivers
traced from the tile's highest spots, kept if it runs at least 1.5 km. It
meanders three times as widely and widens quickly to 8–36 m (small rivers
reach at most 15 m), and is indexed with the small rivers around it. At
that width the lattice's steps would show, so its course is averaged over
80 m either way. It fills hollows smaller than 2 ha and runs on over them
rather than leaving a pond. Rivers are traced apart, so two would run down
a shared valley side by side: instead (`join.rs`) a big river ends where it
reaches a longer one, and a small river where it reaches a big one. Only
big rivers grow past `BIG_RIVER_WIDTH`, so the width tells them apart; old
river cities stand only on them.
A river follows the terrain without erosion or water (`river_base`) down a
10 m lattice, always to the lowest neighbour. In a hollow, a bounded
priority flood (`basin.rs`) raises the water to the saddle, leaves a lake
(with an irregular shore) if the hollow is big enough, and the river goes
on over the saddle. The flood may pool over the river's own course but
never leaves through it, so a river cannot loop back. Lakes that several
rivers leave in one hollow merge into one. It ends
at the sea or after 4.5 km (8 km for a big river). The lattice path is smoothed, given a gentle
meander, and resampled every 10 m; the bed lies below the lowest ground
across the channel, never rises, stands level with lakes it passes, and
follows a lake's carved bank down into it rather than hanging over it.
Rivers are traced apart, so where their water meets they are settled when
indexed (`meet.rs`): a lake sinks to the level of any channel carved below
its shore, and a river reaching lower water (another river, a lake, or a
later stretch of its own course) drops its bed to just under it, falling
at most 2.5 m per 10 m upstream of there. A reach that climbs back out
holds no water.
Only rivers that reach a tile are settled when it is indexed, against all
the water around them.
Traces are cached per tile and their reaches and lakes indexed per chunk
cell, so a point looks only at nearby water. Water carves a channel and
banks into the ground and, where its surface would stand above the land
beside it, raises a rim or levee to hold it: at most 3 m, within 30 m of
the water, fading gradually, and none for water at sea level, so river
mouths do not build mounds out of the sea. Each chunk draws strips
for its reaches and fans for its lakes with the sea material (`RiverWater`);
where a deeper reach undercuts another at a confluence, only the deeper
water is drawn. Upstream of itself a reach's valley climbs as steeply as the
river above it, so the pool below a waterfall does not hollow out the cliff
under the water above. River beds and shores get gravel, trees and rocks keep off
them, and places are not built near water. Cars wade through rivers, lakes and marsh pools
([swamps.md](swamps.md)) as through the sea ([driving.md](driving.md)).

## Survey (`gameplay/terrain/survey.rs`)

While a world loads, the rivers, sites and roads that the first chunks need
are worked out before any chunk is asked for, split into small jobs that run
side by side. Each step needs the caches the one before it filled. Further
land is worked out by the chunk tasks that first ask for it. Every terrain
cache is a `OnceMap` (`gameplay/terrain/once_map.rs`): each key is worked out
once, and tasks asking for it meanwhile wait for that answer rather than
repeating it. An answer must never depend, however indirectly, on its own
key, or the task working it out waits on itself.

## Biomes (`gameplay/terrain/biome.rs`)

A moisture noise (about 1.6 km features) picks the land biome: Rocky
(dry), Meadow, Forest (wet).
Farmland takes over wide gentle regions by its own mask
([farmland.md](farmland.md)). Swamp takes over some very wet, low inland
country by its own mask ([swamps.md](swamps.md)).
The rare Fjord biome is placed by its own wide, low-frequency mask instead:
inside it, the sea and the low coastal land around it (the continent layer,
owned by `BiomeMap`) drown, but only beside a broad sea (the continent
layer's first two octaves), so fjords open onto the sea instead of forming
inland pockets. They drown into open water crossed by a network of narrow, winding
land passages, with tall, sheer, ridged rock peaks on wide bases rising
from the water between them (domed and ridged even when small, and
shrinking where the broad land nears sea level, so none stands on dry
land like a slab); hills and mountains still stand
(`TerrainHeight::fjord_height`). Passages are two sets of domain-warped
noise lines, so they bend, branch, and meet. Each has a rounded, rolling
crest roughened by fine noise, wavy shores of varying width, and shallows,
and slopes into the water at natural angles; trees grow on the crests.
Peaks rise only well inside a fjord, never half-blended into the land at
its edge, and fjord water cuts into the land only well inside it too, so a
passage ends in a short head rather than a long half-depth trench. Fjords cover about 6% of the map. Elsewhere, a low-frequency
mask puts cliffs on some sea coasts, never inland lakes (`shore_cliffs`): land just
above the water is lifted 6–22 m over a few metres along a ragged line.
Coves (a 90 m noise) taper the cliff away over tens of metres along the
shore, so walled coasts and sea pockets usually have a ramp out of the water. Each
`Biome` has `BiomeParams`: ground colours, relief (multiplier on the hills),
and tree and rock density. Weights blend neighbouring biomes so colours,
heights, and density change smoothly. To add a biome, add a variant and its
params; to add a new kind of variation, add a field to `BiomeParams` and
read the blended value where it applies.

## Treelines (`gameplay/terrain/treelines.rs`)

About half of the 340 m cells hold a gently bent line of trees of one kind,
120 to 300 m long and sometimes two rows wide, of which only the trees on
meadow stand. `scatter.rs` places them, off roads, places, fields, and water.
Nearly half have a wooden fence beside them.

## Things people put up

`furnishings.rs` says where fences, bales, haystacks, potato piles, and picnic
tables stand; `breakables.rs` has their meshes (vertex colours, one material).
They are standing props (`debris.rs`) like trees: a car, an enemy, or a weapon
breaks them, and all but potato piles burn. They cost little speed and no
durability. Bales roll away whole and fences fall over; the rest is replaced by loose pieces
(`crumble`), marked `Fragment` so praise counts one thing broken.

## Roads

Roads, bridges and ramp trucks: see [roads.md](roads.md).

## Map export (`gameplay/terrain/export.rs`)

The console's `map` command samples a square around the car at 512×512
pixels (`TerrainHeight::stages`) and writes a folder named after the seed,
centre, and span under the data folder's `maps/`: `map.png` (shaded relief
with water, places, and the car), one image per generation stage (height,
broad shape, erosion, water carving and levees, biomes, continents, fjord),
and `info.txt`, which explains each image's encoding and lists the seed,
the lakes as carved (with overlapping shores), the rivers passing through,
and the places. Sampling is split over half the machine's cores.

## Places of interest (`gameplay/terrain/sites.rs`, `gameplay/places.rs`)

Each 600 m region usually (95%) holds a candidate site (warehouse, gas
station, or farm), picked from the seed at a point kept far enough inside the region
that only its own region affects a point. A candidate stands only if its
pad is above the beach, below the snow, within 16 m of the ground around
it, and its pad and blend are clear of rivers and lakes; about 40% stand; the result
is cached per region in `SiteMap`. The height field flattens the pad to the
ground at its centre and blends back over `PAD_BLEND`; `Site::cover` lays
dirt for farmyards and ploughed rows and `Site::paving` the forecourt and the
warehouse yard. A site is turned so its road runs through it, with the
buildings on one side ([roads.md](roads.md)). Props,
pickups, and enemy spawns keep off pads (`TerrainHeight::on_site`). Far
bigger towns are placed apart from these: see [towns.md](towns.md).

`places.rs` builds a site when the chunk under its centre loads, as a child
of that chunk: `places/layout.rs` lists primitive pieces (boxes, gable
prisms, columns, domes) laid out from the site's seed, shared unit
meshes are scaled per piece, and solid pieces (walls, pillars, silo, bales)
get static colliders; roofs, fences, and trim do not. Buildings are
models (`Building` in `places/pieces.rs`, built by
`tools/blender_buildings.py` and `tools/blender_places.py`); their pieces
keep the colliders and are drawn only without the model.

## Chunks (`gameplay/terrain.rs`)

The world is 64 m chunks of 64×64 cells (1 m) around `TerrainFocus` (the start
point while loading, then the car), within `GraphicsSettings::view_distance`
chunks. Chunks outside the radius plus one are despawned. Generation (mesh,
collider, prop placement) runs on the async task pool, at most
`MAX_TASKS` at once, nearest first, and also around where the car will be in
`LEAD_TIME`. `patch.rs` samples each layer once per
grid point and shares it between neighbours (slopes for erosion, normals,
ground cover); its heights must stay exactly those of
`TerrainHeight::height`. Each chunk gets a render mesh and an
Avian heightfield collider with the same triangulation (with parry's
internal-edge fix, so nothing catches on cell edges), so the car drives on
exactly what is drawn. The ground is drawn at four levels of detail
(`lod.rs`), one child mesh each, with a vertex every 1, 2, 4 and 8 cells;
they hand over at 96, 192 and 384 m from the camera, crossfading over 16 m
per pixel by its distance (each level has its own material carrying its
band, which `ground.wesl` and `ground_prepass.wesl` dither by), so a handoff
is a ring around the camera, not chunks fading. A level's mesh is drawn,
abruptly cut by `VisibilityRange`, wherever any of its pixels can fall in
its band; the mesh's reach is rounded up to 8 m so chunks share a few
ranges, as Bevy never frees a range's slot and culls wrongly past 65,535
distinct ones. Coarse vertices keep their own height and average the normal and
ground weights over the cells they stand for (along an edge only along it,
so neighbours agree). Every level hangs a skirt below its edges, deep
enough for the widest crack between any two levels. Chunk and prop meshes carry `DistanceFade`: Bevy's
`VisibilityRange` dithers them out between the two `visible_range`
distances, inside the loaded area, so the land ends in the sky instead of at
a visible edge. Props dither as a whole; the ground shader dithers each
pixel by its own distance (the `tile.zw` uniform), and chunks are only
culled once wholly past the end, so the horizon is a circle, not chunks.
`ground_prepass.wesl` discards the same pixels from the depth prepass, or the
sky and water could not draw where the land has faded. An observer adds the
`VisibilityRange` as a mesh spawns, so nothing shows unfaded for a frame.

## Ground material (`gameplay/terrain/ground.rs`, `ground.wesl`)

The mesh carries the ground-kind weights (grass and dirt in UV0, rock and
sand in UV1, asphalt in the vertex colour's alpha, field soil in a positive tangent
`w` and mud in a negative one, as the two never share ground, snow the remainder) and
the grass tint (vertex colour). The shader blends eight kinds from seven texture-array layers
(mud is the dirt layer darkened, smoothed, and a little glossy) per pixel, sampling only
those with weight there, sharpened by each
layer's height map, projects flat kinds from above and dirt and rock from
three sides, samples top-down projections without a visible grid (two randomly offset
samples cross-faded by noise, after Inigo Quilez), adds broad brightness
patches, and keeps the
scanned roughness in a matte range with low reflectance.
Textures are `assets/textures/ground_*.webp`, built by
`tools/pack_textures.py` from CC0 sets (`assets/textures/CREDITS.md`);
mipmaps are generated on load. Without them each layer is its average
colour.

## Grass (`gameplay/terrain/grass.rs`)

Wild flowers grow among the grass blades as four muted species (about 3%
of blades, in clumps, heads just above the grass); `max_widening` is held
at 1.6 so far ones do not swell. The ground shader adds more:
`TerrainHeight::flowers` (a strip along road verges and noise patches over
open meadows, thinning in forest shade) rides in the vertex colour's alpha
as a negative value (asphalt uses the positive range; they never share
ground). Up close they are small muted dots in a 0.45 m jittered grid; far away
each stays a faint speck about half a pixel wide instead of vanishing or
swelling, with a light tint of their average colour on top.

Every chunk keeps a grass heightmap and density map built on its task from
the mesh (bilinear, 0.5 m). A chunk's grass and each crop get a bevy_grass
field while the chunk's nearest point is within the grass distance of the
car (crops 82 % of it), kept 24 m further so a border does not flicker.
bevy_grass's field table holds 256 entries (one per field and per species)
and drops fields past them. So that far grass fits, only grass within 100 m
of the car has its flower species (four entries a field); beyond, the ground
shader's specks stand in. Should the table still fill, fields go nearest
first, those there already rank 24 m nearer than they are, and a new one must
leave 16 entries free, so that no two chunks keep swapping places. The
limit on chunk slices is at its maximum: past it bevy_grass drops whole
patches, others each frame. Grass grows where the
grass weight is high, sparser in dry and forest biomes. Blades share one
colour, since a field takes a single tint that would step at chunk
borders; biomes show in the ground between them. The style is a dense, knee-high meadow whose blade colours average the
meadow biome's grass colour; the ground grass layer is tinted slightly
darker than that, like soil between blades, so gaps read as depth. Each wheel has a `GrassInteractor`, so tyres leave tracks. Loading ends once the chunks within
`READY_RADIUS` of the start exist and the world can be drawn
(`gameplay/warmup.rs`): the camera, sky, sea, clouds, and nearby grass are
spawned when loading starts, behind the loading screen and looking at the
start, so their shaders compile there; play begins after the render
world's pipeline cache has had nothing waiting for `STEADY_FRAMES` frames
in a row and the ground and cloud textures are ready. Bevy blocks a frame on
any new copy-to-window pipeline, so the one for stacked cameras is compiled
during the first menu; asked for while loading, it would freeze the menu
until the world's shaders were done.

## Props (`gameplay/terrain/scatter.rs`)

Props are placed per chunk from a SplitMix64 seeded by the world seed and
chunk coordinate, so a chunk that streams back looks the same. Rocks
(`rocks.rs`) lie in clusters around one big boulder, a cluster to a few
chunk-sized cells as the biome's rock density says and twice as often on
steep ground, with rare lone boulders between; each sits at the lowest
ground under its footprint, slightly sunk, so none hangs over a slope. Each
is a static body, a child of its chunk; a tree collides only with its trunk,
so the car brushes through foliage. The collider sits on the prop's own
entity (`body_collider`), not a child: Avian rewrites a child collider's
position and refits its bounds every physics step, which for thousands of
props cost most of the physics time. Railings and fixtures do the same.

Standing props are sensors. When the car touches one, `terrain/debris.rs`
takes a share of the car's speed by the prop's size and knocks it along the
car's path; it never touches the car again. What is rooted (trees, bushes,
fences, railings, electricity poles) loses its body and tips about its base
(`terrain/falling.rs`): the blow sets how fast it swings, its weight does the
rest, and a ray along it stops it on the ground or whatever else is solid.
Fences and railings fall across their length. What is loose becomes a dynamic
body and tumbles. Debris fades out over its last 4 s and despawns after 10 s.

## Wild plants

Wild trees and bushes: see [vegetation.md](vegetation.md).

## Imposters (`gameplay/terrain/imposters.rs`)

Tree and bush model leaves (their alpha-masked parts) get normals pointing
out from the middle of the canopy as the models load (`leaf_normals.rs`), and
light one-sided, so a crown shades as one rounded mass; imposters are baked
from these meshes and match.

Far trees, bushes and rocks are one quad each that turns about the prop's upright
axis to face the camera and samples a sprite sheet of its variant seen from
16 sides, cross-fading the two nearest. Its mesh dithers over into the quad
across 10 m at the kind's handoff (trees 40 m, bushes 25 m, rocks 30 m) through
overlapping `VisibilityRange`s (`Detail`); with a view too short for that,
the mesh draws the whole way. In shadow cascades the quad faces the light.
A knocked-over prop drops its imposter.

The sheets are baked once at startup from whatever each kind looks like
(models or primitives), so they follow the `.glb` files with nothing to
regenerate. `imposters/bake.rs` sets each variant up 16 times, turned a step
apart, far below the world on its own render layers, and two orthographic
cameras draw them at twice the final size: unlit colour, and normals in the
model's own space so the sun lights imposters as it lights meshes. Once no
pipeline is waiting the sheets are read back, and `imposters/sheet.rs`
shrinks them, bleeds colour past the silhouette and builds mips that keep
the silhouette's coverage; each kind becomes one texture array, a layer per
variant. Chunks and the loading screen wait for the bake.

## Models

- `assets/props/tree.glb`, `assets/props/bush.glb`, `assets/props/rock.glb`, `assets/props/dead_tree.glb` and their variants
  (`tree-1.glb`, `tree-2.glb`, ...) replace the primitive prop meshes
  (colliders stay as generated). Each prop picks a variant from its yaw, so a
  chunk that streams back looks the same. Finished chunks wait until every
  model file has loaded, and so does the loading screen. Props may have several
  primitives and textured materials (trees use alpha-masked leaves). The
  shipped trees come from `tools/make_trees.mjs` (EZ-Tree) and the rocks
  from `tools/blender_rocks.py` (Poly Haven scans).
- Road furniture and farm kit exist only as models
  ([fixtures.md](fixtures.md)).
- `assets/worlds/start.glb` is placed at the origin; an Empty with the
  `CarSpawn` component chooses where a new game's car starts.

See [assets/worlds/README.md](../../assets/worlds/README.md) for authoring.

## Saves

A save stores the seed, the car position and heading, and the distance
driven (`gameplay/persistence.rs`). Loading regenerates the same terrain.
