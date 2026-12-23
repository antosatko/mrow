# The Spires

`gameplay/terrain/spires/`, `gameplay/spires.rs`. A drowned forest of rock in
a strait, crossed from shore to shore by one sea road about 2 km long. It is
meant as a rare find.

## Where they are (`spires/mod.rs`)

`SpiresMap` tries spots in each 8 km cell for a strait that is mostly open sea
between two dry shores, and gives some of the cells that have one a single
`Crossing`. It looks only at the continent layer, so nothing else in the world
has to be known first. None is near the start. Sites, towns and stations keep
off a crossing, and other roads and railways take it for deep water
(`CLOSED`).

A `Crossing` holds everything in its own frame: the road's course, the rocks,
falls, plants and roadside models.

## The road

`course.rs` cuts the road into beats that alternate tight and open: shore,
arch, viaduct, gallery, falls, slot, lagoon. `layout.rs` stands the rocks to
suit the beat. The ground under the road is a bank of the height field
(`ground.rs`); the viaducts between are meshes with their own colliders
(`viaduct.rs`).

`terrain/roads/sea_road.rs` makes it part of the road network: each shore has
a spur to the nearest road it can climb to. Crossing and spurs are cached
apart, since a spur needs the land's rivers and sites and takes seconds; a
background task prepares them well before the car comes near. A shore with no
road in reach has no spur.

## Rock and water

Rocks are solids given by distance (`rock.rs`), meshed with surface nets
(`surface.rs`) at a fine and a coarse size. `gameplay/spires.rs` builds the
pieces near the camera on the async pool, at most three at once. The fine
mesh waits for the coarse one, and is the collider. Loading and teleports wait
until the pieces around the car stand. A rock's entity is at the rock's own
middle, as the fade between the two is measured from there.

`rock.wesl` draws them with the ground's textures, moss on ledges and wet
near the sea. `fall.wesl` draws the falls, threads of white water that
follow the rock face (`falls.rs`), and their spray.

## Mist (`environment/mist.rs`)

A full-screen pass marches through layered mist over the Spires against the
depth prepass. `LandMist` (`environment/air.rs`) adds thin haze there on top.

## Along the road (`wayside.rs`)

Lanterns on posts and parapets, always lit; rune stones, cairns, shrines and
boats. They are fixtures ([fixtures.md](fixtures.md)), so light ones are
knocked over.

`Biome::Spires` was once `Biome::Fjord`: Blender files or console scripts
that name the biome need the new name. No shipped world names it.
