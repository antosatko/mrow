# The Reefs

`gameplay/terrain/reefs/`, `gameplay/reefs.rs`. A short stretch of rocky
coast: cliffs, stacks and skerries, a lighthouse on a headland, and close
by it a cove with an earth pier that ends in a harpoon gun. Two wrecks lie
within a few hundred metres of the shore. It is
as rare a find as the Spires; `tp reefs`, `tp lighthouse` and `tp harpoon`
lead there.

## Where they are (`reefs/mod.rs`)

`ReefsMap` tries spots in each 8 km cell for a shore with open sea before it,
and gives some of the cells that have one a single `Reef`. Like the Spires it
looks only at the continent layer, and none is near the start. Sites, towns
and landmarks keep off it, roads take it for closed, and rivers go round
(`Reef::divide`): it counts as a hill when the land is drained.

A `Reef` holds everything in its own frame: X along the shore, Z out to sea.

## Ground and layout

`ground.rs` shapes the coast: cliffs, the headland, the cove's beach and the
sea floor. `layout.rs` adds what stands on it, all as part of the height
field: the pier (66 to 101 m), stacks with stumps about them, skerries, and
the path from the lighthouse to the pier. It also places the outbuildings,
which are fixtures ([fixtures.md](fixtures.md)), and picks where the wrecks
lie. Trees keep off the rocks and the brow, and are few within the Reefs.

## Lighthouse (`reefs/lighthouse.rs`)

Interact near the tower lights it or puts it out; it starts lit, and what the
player chose lasts until the drive ends (it is not saved). The reflector takes
a while to get up to speed. Its two beams are additive cones, plain in the
dark and faint by day, each with a spot light that sweeps the ground.

## Harpoon gun (`reefs/harpoon.rs`)

Interact beside it, nearly standing still, mans it and leaves it. While
`Manning` holds a gun, `ActionInput` keeps nearly every action from the car
and `ActionInput::manned` reads them for the gun: the mouse aims, the fire
and aim keys work as on the roof turret. Irons fall under gravity, trail a
line until the next is loaded, stick in ships and ground, and sink in the sea.
They do no damage. It works in every mode but races.

## Wrecks

`ships.rs` lays them out with the ships of the Spires, marked `Wrecked`: they
roll and creak, but have no lamps, engine, horn or fire. Their forward guns,
which still turn, point at the lighthouse.
