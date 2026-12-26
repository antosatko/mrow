# The Reefs

`gameplay/terrain/reefs/`, `gameplay/reefs.rs`. A short stretch of rocky
coast: cliffs, caves, stacks, arches, basalt and reefs in the surf, a lighthouse on a
headland, and close by it a cove with an earth pier that ends in a harpoon gun.
Three wrecks lie within a few hundred metres of the shore. It is as rare a find
as the Spires; `tp reefs`, `tp lighthouse` and `tp harpoon`
lead there.

## Where they are (`reefs/mod.rs`)

`ReefsMap` tries spots in each 8 km cell for a shore with open sea before it,
and gives some of the cells that have one a single `Reef`. Like the Spires it
looks only at the continent layer, and none is near the start. Sites, towns
and landmarks keep off it, roads take it for closed, and rivers go round
(`Reef::divide`): it counts as a hill when the land is drained.

A `Reef` holds everything in its own frame: X along the shore, Z out to sea.

## Ground and layout

`ground.rs` shapes the coast as part of the height field: the plateau, the
headland, the cove's beach, narrow clefts and the sea floor, and what covers
them (`Cover`): shingle, a wet strip and a line of weed on the beach, bare rock
by the brow, gravel on the pier. The cliff's step in the height field stands
back (`behind`) from the shore line, so that the face of rock can stand before
it. `layout.rs` adds the pier (66 to 101 m), the lighthouse's
fenced yard of trodden earth with the keeper's pickup, and the lanterns. The
buildings, lanterns and pickup are fixtures ([fixtures.md](fixtures.md)),
which `scatter.rs` must list (`reef_stand`) to let them stand there; the
fences are built in `furnishings.rs`. It also picks where the wrecks lie. Trees keep off
the brow, and are few within the Reefs.

## Road (`reefs/road.rs`)

A dirt road comes off the land, where lorries turn round in a loop, and runs
from the lighthouse's door down the cove and along the pier. `Road::carve`
levels the ground and presses in two wheel ruts, and `Road::wear` says where
it is bare earth, churned or grown over.

## Rock

`rocks.rs` says which rocks stand where, and keeps the gun's view of the wrecks
and the water round the pier clear. There are three kinds:

- Crags (`crag.rs`) are solids meshed like the rocks of the Spires
  (`terrain/solids/`): the cliff's face in stretches with sea caves, stacks,
  arches (one off the headland), the blowhole's shelf, and the ribs of the
  reefs. All are weathered by one bed of stone that dips the same way
  everywhere (`DIP`), which `rock.wesl` also colours them by.
- Basalt (`basalt.rs`) is fields of columns, each a prism cut to fit its
  neighbours: a causeway from the cove out to sea that can be driven on, a wall
  against the cliff before the lighthouse, and stacks.
- Boulders (`boulders.rs`) lie under the cliffs, on the beach and along the
  pier's flanks.

`gameplay/reefs/rocks.rs` builds them near the car on the async pool, coarse
and then fine; the fine mesh is the collider. Loading and teleports wait for
those by the car. `rock.wesl` draws them with the ground's textures and the
belts of a rocky shore above the water: weed, barnacles, black lichen, orange
lichen, turf.

## Waves (`surf.rs`)

`Surf` works out once how many seconds a wave needs from the open sea to each
spot: waves slow down over shallows and go round rocks, so their crests bend
toward the shore. With the waves' height there, that gives how far the sea is
lifted anywhere at any time. The same sums are done in three places that must
agree: `Surf::lift` (cars float on it), `surf_lift` in `environment/sea.wesl`,
and the wet marks in `rock.wesl`. They go by the shaders' clock.

The sea over the Reefs is a mesh of its own (`gameplay/reefs/surf.rs`), and the
disc of the sea leaves that part out. Each place where waves strike rock
squarely (`Strike`) throws up spray as a crest comes in, and good waves drive
the blowhole on the far side of the cove. Storms raise the waves.

## Lighthouse (`reefs/lighthouse.rs`)

It is lit every night and out by day (`reefs.rs`, `keep`). Interact near the
tower lights it or puts it out until the next dusk or dawn. The reflector takes
a while to get up to speed. Its two beams are additive cones, plain in the
dark and faint by day, each with a spot light that sweeps the ground.

## Harpoon gun (`reefs/harpoon.rs`)

Interact beside it, nearly standing still, mans it and leaves it. While
`Manning` holds a gun, `ActionInput` keeps nearly every action from the car
and `ActionInput::manned` reads them for the gun: the mouse aims, the fire
and aim keys work as on the roof turret. Irons fall under gravity, trail a
line until the next is loaded, stick in ships and ground, and sink in the sea.
They wound ships (`Plated`), and one that bites something with a `Haul` reels
it in. It works in every mode but races.

## Wrecks

`ships.rs` lays them out with the ships of the Spires, marked `Wrecked`: they
roll and creak, but have no lamps, engine, horn or fire. Their forward guns,
which still turn, point at the lighthouse. In Adventure they lie buried under
the sea floor instead (`wake/lure.rs`). By night a faint glow breathes over
each, brighter while the lighthouse is out, unless they were sunk
tonight.

## The fight with the wrecks (`ships/wake.rs`)

A long hide and seek, in Adventure only. The wrecks are not after the player:
they look for the light that would have brought them home, and hunt who put
it out. The game never says so; their lamp does, in Morse (`morse.rs`), and so
does what they do.

Putting the light out by night and driving onto the pier wakes the river
monitor and her two gunboats. The player may then go anywhere within reach of
the gun or the lighthouse. Cover is only what the coast has: cliffs, stacks,
basalt and the land behind the brow. The pier has none.

- **What they know** (`hunt.rs`). The guns and the helm go by `Hunt::known`,
  never by the car itself. The monitor's searchlight sees a car in its beam if
  no rock stands between; gunboats see one close by; a shot gives away about
  where it came from, again and again while the player keeps shooting. The beam follows slowly enough to outrun. Having lost the car she
  shells where it was for a while and searches wider and wider. With the
  lamp shot out she throws star shells instead, and hunts by their light.
- **Close in**. Their machine guns do not wait for the lamp: they shoot at a
  friendly helicopter or the car as soon as it is near and in the open. Shot
  out one by one, they leave the helicopter free to work. It holds its fire while they
  mourn and on the last run (`Truce`).
- **Who they are** (`crew.rs`). The captain is slow, and when she has lost the
  player she sails to a place that sees behind their cover, so no hiding
  place lasts. The gunboat that lay nearer to her is loyal and keeps between
  her and the player. The other runs at the shore and leaves mines that drift
  in. When one sinks, the rest cease fire and toll their bells; a shot fired
  into that silence ends it and makes them shoot faster. Without the
  reckless one the loyal one leaves her side to do the same; without the loyal
  one she comes in close.
- **How they sail** (`voyage.rs`, `waters.rs`). `Waters` charts deep spots
  clear of rocks once as they wake, and orders only go to those with a clear
  way.
- **The acts** (`wake.rs`, `Stage`). They hunt in the open first. Once they are
  hurt enough, fog comes in (`Weather::haunt`), their glow goes out, and only bells, flashes
  and the beam tell where they are. The captain cannot be sunk before
  she is down to `LAST`; then she turns her lamp on the dark lighthouse and
  sails for the shore.

It ends in one of two ways. Sunk, the captain takes the rest down with her;
they leave a chest (`wake/chest.rs`) that drifts in off the harpoon gun and
opens once it is reeled in: the coaxial gun, or two other upgrades if the
player has that, and scrap. `Visits::laid` keeps them away until the next
night. If the player lights the lighthouse during her last run, they go home
(`wake/home.rs`): the guns stop, the sunk rise, and all sail out. They leave the
drowned lamp, a utility that hides the car from raiders, and `Visits::rested`
keeps that coast at peace for good, with three lamps far out by night.
Lighting it earlier, leaving, or daybreak buries them again.

`bosses.rs` holds what this fight shares with the armoured train
([railways.md](railways.md)) and tells the HUD how it stands.
