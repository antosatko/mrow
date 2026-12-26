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
(`terrain/solids/surface.rs`) at a fine and a coarse size. `gameplay/spires.rs` builds the
pieces near the camera on the async pool, at most three at once. The fine
mesh waits for the coarse one, and is the collider. Loading and teleports wait
until the pieces around the car stand. A rock's entity is at the rock's own
middle, as the fade between the two is measured from there.

`rock.wesl` draws them with the ground's textures, moss on ledges and wet
near the sea. `fall.wesl` draws the falls, threads of white water that
follow the rock face (`falls.rs`). Where one lands, `spires.rs` keeps up spray
as particles ([particles.md](particles.md)). A fall is built with its
rock's coarse mesh and fades about the same middle, so the two appear
together. Each cliff of falls beside the road has a cave behind its middle one.

## Mist (`environment/mist.rs`)

A full-screen pass marches through layered mist over the Spires against the
depth prepass. `LandMist` (`environment/air.rs`) adds thin haze there on top.
Whatever has a `MistLamp` or `MistBeam` glows in the mist, up to 40 lamps and
4 beams, the nearest first: the pass adds the light the mist scatters on each
line of sight, up to what stands there, so shapes before a light are dark
against it. Lights outside the Spires do not show in it. The console's `tune mist-lamps` and `tune mist-beams` scale them.

## Along the road (`wayside.rs`)

Lanterns on posts and parapets, always lit; rune stones, cairns, shrines and
boats. They are fixtures ([fixtures.md](fixtures.md)), so light ones are
knocked over.

## The pier (`pier.rs`)

One shore has a pier into deep water, with a track down to it from the sea
road. Of many spots beside the road, `Pier` takes the one with the deepest
water and the most room, and keeps rocks and skerries out of a berth beside
it. It is two fixtures, so the outer half can go on its own.
`Crossing::pier` gives its place, and `tp pier` leads there.

## The ships (`ships.rs`)

The patrol ship President Masaryk ([masaryk.md](masaryk.md)) and the gunboats
OMd 1 and 2 stand at each pier twice: moored along it, and lying off it in
deep water with their guns trained on it. At least 120 m farther out the
gunboats lie once more, with a nameless river monitor that flies no flag
(`Crossing::offing` finds the room, and
`tp ships` faces them from the end of the pier). Their shapes are solid, but
they neither sail nor take damage. Only the Masaryk's raft sails, when it is
sent out with a machine gun or a mine ([masaryk.md](masaryk.md#the-raft)). The trained guns fire a salvo now and then
(`ships/guns.rs`), only for show: the shells fall into the water short of the
pier and hurt nothing. A flotilla is there while the land around it is in view.

Their lights (`ships/lights.rs`) burn day and night, as the mist hides grey
ships: lit portholes, lamps under the yards that show the decks, side lamps, and the
big ships' searchlights. These
sweep about the way the guns are trained, or over the open water when
moored, and their beams end at the first rock.

A ship's body is one plain hull up to its deck. On it, each thing worth
aiming at has its own box or drum (`ships/hitboxes.rs`): turrets, machine
guns, bridge, searchlight, funnels and engine room, and the mines on each
side of the monitor's stern. Each is a child entity with its collider and a `ShipPart`,
so a hit names the part, and `ColliderOf` the ship. Nothing reads that yet
but the sparks of a shot. The console's `tune hitboxes 1` draws them. They
keep still while the model sways.

Which nodes of the models turn or come apart is in `assets/worlds/README.md`.

## What lives in the deep

A sea serpent is to come. Until it does, only the world hints at it, and no
text names it: small pillars with a serpent wound round them, before
viaducts and at the pier; stone jaws in the cave behind a waterfall; a rune
stone with a ship in a serpent's mouth; a fang on a cairn; a boat with a
bite out of it. The last three are variants of ordinary roadside models, so
most crossings show only some.

How the place, the hints and the fights sound is in [audio.md](audio.md).

`Biome::Spires` was once `Biome::Fjord`: Blender files or console scripts
that name the biome need the new name. No shipped world names it.
