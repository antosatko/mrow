# Props

Where wild trees and bushes grow is in [vegetation.md](vegetation.md).

## Placing and knocking over (`gameplay/terrain/scatter.rs`)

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

## Imposters (`gameplay/terrain/imposters.rs`)

Tree and bush model leaves (their alpha-masked parts) get normals pointing
out from the middle of the canopy as the models load (`leaf_normals.rs`), and
light one-sided, so a crown shades as one rounded mass; imposters are baked
from these meshes and match.

Trees and bushes have a middle level between model and imposter
(`thin.rs`), made as the models load: branches, which the models hold as
separate tubes, get fewer sides and rings, and a random share of the leaf
cards stays, each drawn larger so that the crown keeps its density. Parts that
are not built of tubes or cards stay as they are. It takes over at 20 m for
trees and 8 m for bushes (`thins_at` in `scatter.rs`).

Far trees, bushes and rocks are three upright cards each that cross on the
prop's axis and stay put as the camera moves, so they have depth. Each side of
a card shows its variant as seen from there; a card seen nearly edge-on
dithers away, as the other two then face the camera. The mesh dithers over
into the cards across 10 m at the kind's handoff (trees 50 m, bushes 30 m, rocks 30 m) through
overlapping `VisibilityRange`s (`Detail`); with a view too short for that,
the mesh draws the whole way. The cards cast shadows from
further along the light, so they never shade each other.
A knocked-over prop drops its imposter and lighter model, and the wind no
longer moves it. For the rest of the drive it does not
stand again when its land is loaded anew, and it stays lying where it came to
rest, up to a few hundred of them (`gameplay/terrain/wreckage.rs`).

The sheets are baked once at startup from whatever each kind looks like
(models or primitives), so they follow the `.glb` files with nothing to
regenerate. `imposters/bake.rs` sets each variant up 6 times, turned a step
apart, far below the world on its own render layers, and two orthographic
cameras draw them at twice the final size: unlit colour, and normals in the
model's own space so the sun lights imposters as it lights meshes. Once no
pipeline is waiting the sheets are read back, and `textures/cutout.rs`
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
- `assets/worlds/start.glb` comes with the chunk at the origin, on its ground,
  outside races and where nothing else takes up the spot; an Empty with the
  `CarSpawn` component chooses where a new game's car starts. `camp.rs` cuts
  its model into things that break by themselves. The ground under it is trodden to
  dirt (`camp_ground` in `height/cover.rs`, laid along the model's middle).

See [assets/worlds/README.md](../../assets/worlds/README.md) for authoring.
