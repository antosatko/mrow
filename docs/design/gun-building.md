# Gun building

## Sockets and upgrades (`gameplay/weapons/upgrade.rs`)

Each `MountedTurret` has a `GunBuild`: a tree of sockets. A socket is
tagged by usage (`Socket`): Barrel (how the gun fires), Round (the round
itself), Trail (what it leaves along its flight), Hit (where it lands) and
Blast (where something bursts). Every turret has Barrel, Round, Trail and
Hit sockets (`TurretKind::sockets`); the cannon, railgun and mortar, whose
shots burst, also have Blast.

An `Upgrade` lists the sockets it fits (`fits`, its usage tags) and the
sockets it opens below itself once fitted (`opens`). Explosive opens a Blast
socket for its burst; Shrapnel, Cluster, Bomblets, Chain arc and Delayed
charge open a Hit socket for what their fragments, bomblets, bolts or charge
do. Most upgrades fit every turret; `only` marks gun-exclusive ones (Belt
feed and Spin-up for the machine gun, Slug and Extended tube for the
scattergun, Autoloader, Coaxial gun, Canister shot and Proximity fuse for the cannon,
Capacitor, Overcharge, Prism, Sweep beam and Repeater for the railgun,
Airburst, Barrage, Napalm, Seeker shells, Cluster warhead, Rolling
thunder and Quake shell for the mortar). Upgrades that fire in quick
succession (Autoloader, Repeater, Sweep beam) also cut recoil, and camera
shake follows the remaining recoil. Fast-firing
guns lean on area damage from the shared upgrades; the precise, slow guns
get exclusives that change how they fire or forgive a miss (salvos,
fuses, homing, fanning and lingering beams). The same upgrade can do different things
by socket: Incendiary on Hit or Blast starts a fire there, on Trail sheds
embers that sometimes start fires near the flight path. Sockets nest to
`MAX_DEPTH`; an upgrade at that depth opens nothing.

The Coaxial gun fires a short burst of machine gun rounds after each shell and
opens a Round and a Hit socket for them alone, which take the upgrades every
gun does. It is `exclusive`: neither sold nor carried by raiders, only won
from the wrecks ([reefs.md](reefs.md)).

| Socket | Upgrades |
| --- | --- |
| Barrel | Rapid cycle, Choke, Splitter (three weaker rounds per round, stacks), Overclock, Efficient coils, Stabilizer; exclusive: Belt feed, Spin-up, Slug, Extended tube, Autoloader, Canister shot, Capacitor, Overcharge, Prism, Sweep beam, Repeater, Barrage |
| Round | Heavy rounds, Hot load, Giant rounds, Piercing, Ricochet, Guided, Packed charge (wider blasts); exclusive: Proximity fuse, Airburst, Napalm, Seeker shells, Cluster warhead (splits falling shells, which carry everything else), Rolling thunder (a line of blasts running the On blast steps, `weapons/thunder.rs`), Quake shell |
| Trail | Incendiary, Bomblets, Static field (zaps props it passes) |
| Hit, Blast | Incendiary, Shrapnel, Cluster, Chain arc, Shockwave, Delayed charge; Explosive on Hit only |

A socket is addressed by a `SocketPath`: its index among the turret's own
sockets, then among the sockets each upgrade on the way opened.
`GunBuild::walk` lists sockets depth first, each upgrade's sockets right
after it.

## What a build fires (`weapons/payload.rs`, `weapons/impact.rs`)

`Fitting::of` folds a build into the turret's changed `TurretSpec`
(including `pellets`: every turret fires that many rounds per shot, and the
railgun that many beams), `TurretExtras` (heat rate, spin-up, tube size,
highest charge, salvo size and gap, salvo scatter, prism, sweep,
repeater), and `RoundEffects`: the steps to run on hit and on the gun's own
blast, and what rounds do in flight (pierce, bounces, guidance, size, trail
embers, bomblets and static, airburst, proximity fuse, napalm, seeking).
The cannon and mortar fire a salvo one shell at a time
(`Turret::burst_left`), paying for each shell as it goes. The railgun's
beams live in `weapons/rail.rs`; Trail upgrades work along every beam,
including Sweep beam's lingering one (embers, bomblets dropped from the
line, static zaps near it). Behind a full charge, the Sweep beam also
runs the On hit and On blast steps a few times a second. Upgrades apply in walk
order, so the same tree always gives the same result; the gun's own
sockets come Barrel, Round, Trail, Hit, Blast, so blast scaling from
Packed charge is known before the hit steps that use it. Turrets hold their
fitting and refit whenever `Loadout` changes (`refit_turrets`).

Rounds fly in `weapons/flight.rs`: guided rounds turn toward the crosshair
point they were fired at; a piercing round runs its hit steps at each prop
it passes, a ricocheting one at each bounce, and both run them again where
they stop.

Every round carries its turret's `RoundEffects`. `impact::strike` runs the
hit steps where a round lands (and the blast steps where a shell bursts):
Ignite starts a fire, Burst blasts and then runs its own Blast socket's
steps, Shrapnel throws fragments and Cluster lobs bomblets (rounds carrying
their Hit socket's steps), Chain arc strikes the nearest props and runs its
steps at each, Shockwave throws everything nearby, and Delay plants a
`DelayedCharge` that bursts and runs its steps a moment later. The railgun's beam runs the hit steps at every prop it
passes and at its end.

## Limits

Every shot pays reactor energy for the work it sets off (`weapons/load.rs`):
a rough load counts rounds, bursts, fires and strikes through the whole
tree (pellets, pierce, bounces, splits, trail drops, nested steps), and
each unit beyond the bare gun's adds energy to the shot, so the reactor's
recharge bounds how much a build can spawn. The window shows the cost per
shot against the reactor's size, says when the upgrade under consideration
would go over it, and a notice warns when a fit does; a shot never costs more than the whole reactor, which then fires
once per full refill. As a backstop, at most `MAX_ROUNDS` rounds fly and `MAX_EFFECTS` weapon effects live at
once (`flight::cull_rounds`, `effects::cull_effects`); past that the
oldest go, so builds that multiply their rounds stay playable.

## Fire (`weapons/burn.rs`)

A fire burns on the ground, on a standing tree, or on an enemy car (lit
by cannon bursts, which send `Kindle`), following and damaging it. Ground fires catch trees
within reach; a fire on a tree wears it down until it falls and sometimes
jumps to a tree nearby. Burning trees carry `Burning` so they are not lit
twice. At most `MAX_FIRES` burn at once; ground fires go out first.

## Pickups and the stash (`gameplay/pickups.rs`)

Most upgrades are bought in warehouses and towns ([utilities.md](utilities.md)). Rare
upgrade crates (about one chunk in forty) float over the ground, placed and
filled from the seed (rarer upgrades have a lower `rarity_weight`). Driving into
a crate adds its upgrade to the `Armory` stash and sends a
`GameNotice::Found` toast. `FoundPickups` keeps the chunks whose crate is
taken, so it does not come back when the chunk streams in again. A new run
starts with every crate in place and a small starter kit in the stash
(`Armory::starter`: Rapid cycle, Heavy rounds, Explosive, Incendiary); with the environment
variable `MROW_ALL_UPGRADES=1` it starts with three of every upgrade, for
trying builds out.

## The designer (`ui/gun_building.rs`, `ui/screens/gun_building.rs`)

The gun-building action (Tab or B by default) opens `UiLayer::GunBuilding`,
which pauses the drive. The window draws the whole car as one tree that grows
from left to right: the car ([ui.md](ui.md#car-preview)), its gun and
utility slots, then a card per socket with its line. An upgrade's own sockets
stand to its right, centred on it (`gun_building/tree.rs`). Each socket kind
has one colour, on cards, lines and in text (`socket_highlight` in
`ui/glossary.rs`).

Below the tree is the tray of loose parts, and beside it the details of the
part or place pointed at, else the one held or selected. A place and a part
can be picked in either order, or the part dragged onto its place:

- The tray's tabs (`FILTERS`), with a count each, list the parts for one kind
  of place. Selecting a place opens its tab.
- Holding or dragging a part lights the places that take it and dims the rest.
- A part dragged from one socket to another takes all that hangs on it along.
  Onto a fitted part, the two change places. Whatever else hung there stays on
  the gun where a socket still takes it (`refit` in `gun_building/tree.rs`).
- Dropping leaves the tab as it is, for the next drag.
- Remove, or dragging a part to the tray, returns it and everything on it to
  the stash. A utility comes off its slot the same way.
- The player's other guns lie in the tray too; picking one puts it on the car.

All of it ends in `BuildRequests` or `SlotRequests`
(`gun_building/input.rs`), carried out while paused. The bar at the top shows
a shot's energy against the reactor, and what the part under consideration
would make it. Zen shows only the utility slots.

The scene authors a fixed number of node and tray cards (`NODES`, `TRAY`),
which `gun_building/projection.rs` places, fills and hides. `NODES` must cover the largest tree
the upgrades allow.

## Saves

The gun on the car is a `turret 0` line, each gun left aside a `gun` line, and
the `fit` lines after one belong to it.

Version 4 saves write a `fit 0 <path> <upgrade>` line per fitted
upgrade in walk order (path as dotted indices, such as `3.0.0`), a
`stash <upgrade>` line per stash item, and a `found <x> <z>` line per taken
crate. An upgrade that no longer fits its socket when loading, or was on the
second turret older saves could have, goes back to the stash. Older saves load with nothing fitted, an empty stash and every
crate in place.
