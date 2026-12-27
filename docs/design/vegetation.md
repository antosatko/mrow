# Vegetation

## Placement (`gameplay/terrain/vegetation.rs`)

Placement follows what decides real plant cover (height, slope, moisture,
water, competition) rather than a uniform sprinkle. Woods are patches of a
260 m noise whose share of the land grows with the biome's tree density:
copses in meadow, forest with clearings. Trees are tried on a jittered 8 m
grid, so a stand keeps its spacing; almost every cell inside a wood holds
one, out in the open a few stand alone. A wood's edge (its mantle) has young
trees and the thickest bushes. Each tree takes a species: conifers on high,
dry, rocky, steep ground and at the tree line, broadleaves on low, moist
ground, birch and aspen at wood edges and by water, willows only in
groves around lakes (one by a river is a rare find); a slow stand noise per
species makes neighbours mostly alike. Toward the tree line trees thin and
shrink, and old woods have a few snags. The species rides in bits 28–30 of
the variant (`Species::mark`); tree models are sorted into species by file
name, and without models each species has a primitive. Bushes (`PropKind::Bush`:
hazel, juniper, thorn, willow) grow in mantles, sparsely under the canopy,
in clumps over open land and on dry ground; willow by water, juniper dry or
high. They break like small trees but cost no durability.

## Looks (`gameplay/terrain/plants.rs`)

Without model files each species and bush look is a primitive: lumpy,
faceted blobs (and tiered cones for conifers) coloured by vertex and darker
underneath, sharing one material. Imposters bake vertex colours, so far
plants match near ones. Models and their names:
[assets/worlds/README.md](../../assets/worlds/README.md).

Tree models get thicker crowns as they load (`thicken` in `thin.rs`): a share
of their leaf cards (`THICKER`) is drawn twice, the copy turned about its stem.
Lighter models, imposters and shadows are made from the thicker crown. Willows
and bushes stay as modelled.

## Wind (`gameplay/terrain/wind.rs`)

Tree and bush models are drawn with a `StandardMaterial` whose vertex shader
(`wind.wesl`, for the main pass, the prepass and shadows alike) leans a plant
with its height as gusts roll by, rocks its branches and flutters its leaves,
which carry how freely they move in their second UV set. It blows the way
the grass's wind does, and both follow the weather: harder in rain and about
three times as far in a storm. Imposters, dead trees and what rays
hit stand still, and so does a plant that was knocked over: it gets its plain
material back.

## Ground cover (`gameplay/terrain/cover.rs`)

One try per 4 m cell: ferns in patches on the forest floor and along wood
edges, dry branches and mossy rocks under the trees, tall weeds and clumps of
wild flowers on road verges and wood edges, and now and then a flower or weed
out in the open. They keep off what trees keep off. All are fixtures
([fixtures.md](fixtures.md)) drawn only near the camera (45 m, mossy rocks
70 m); the plants have no body and the rocks are knocked aside like others.
The models are Poly Haven scans split into single plants by
`tools/blender_props.py`; without them there is no ground cover.
