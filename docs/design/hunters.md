# Hunters: the tank, its spotter and the helicopter (`gameplay/hunters.rs`)

A tank with its spotter, and a helicopter, hunt the player away from the places
raiders hold, in Adventure only and one of each at a time. `Prowl` counts the driving until the tank
comes again, and `enemies off` stops it; the helicopter comes only when the
transmitter calls it. The console's `spawn tank` and `spawn heli` order one.
Each is a kinematic body that places itself every physics
step (`railways::shove`, so it pushes the car as a train does), carries
`Plated` (`bosses.rs`) to be shot at, and pays scrap and an upgrade.
`Hunter::fighting` says whether it is after the player, for the music, and
`Hunter::music` which.

`tools/blender_t17.py`, `blender_mu6.py` and `blender_hunters.py` build them in `assets/hunters/`; the game finds the moving nodes by name.

## The tank (`hunters/tank.rs`)

It appears 150 to 270 m off where `woodiness` is high, and picks goals in the
woods. Its engine and tracks (`Drone`s) carry far, so the player hears it
before seeing it: it wears fir boughs over its paint.

It sees little: only the way the turret looks, less far among trees and at
night, though it hears an engine close by and feels being shot at.
It hunts on for `MEMORY` seconds after it lost the player, still from the
woods. The gun fires `Bombard` shells, the coaxial gun ordinary hostile
rounds when near.

`hunters/drive.rs` drives it and the spotter (`Crawler`), each by the measures
of its `Gear`: a ray under every road wheel gives the plane it
stands on and each wheel's rise, and it topples the trees in its way that are
not `sturdy`. A second system writes the body's place, since rays read
those of all bodies. Killed, it burns and its turret flies off.

## The spotter (`hunters/spotter.rs`)

A tankette that comes with every tank. It makes up for the tank's bad eyes: it
sees far and wide, and once it has watched the player for `TELLS` seconds the
tank knows where to shell. Shaking off or killing the spotter blinds the tank
again. On the prowl it trails the tank; on the hunt it goes a little before it,
off the line of fire, and it fights on alone if the tank dies.

Its turret has a machine gun, and the two in its hull fire only at what is
nearly straight ahead. It throws the smoke (`hunters/smoke.rs`), which hides what is
behind it from the player's auto aim and from the hunters' own eyes. While the player is near it drops
`HostileMine`s behind it, a few at a time; shooting one sets it off.

## How they fight together

Both want room between them and the player. The tank backs away in reverse, its
front to the player, when that is nearer than `KEEPS`, and otherwise takes a
place in the woods within range. Once the spotter has shown it the player it
throws a wall of smoke between them; harm to either brings the next one sooner.
Behind it the tank withdraws farther or holds still, and the spotter tucks in
beside it.

A car is much faster than either, so one who charges (`RUSH`) must be stopped
otherwise: the spotter (`hunters/spotter/cover.rs`) at once throws a wider wall
of smoke in its path and a belt of mines about it, and the tank backs away
faster and aslant. Coming from the side, or slowly past the mines, beats that.

Smoke blinds both hunters. What sees through it is the tank's red reflector
(`hunters/reflector.rs`) on the mantlet, so only along the gun. It lights when
smoke stands before the last place the tank knows of; if the player is not
there the turret sweeps, and it fires only near the middle.

That is also the player's chance: the beam makes the smoke glow, and since it is
turned on the player, the red spot in the wall lies in line with the tank. Auto
aim stays blocked, but shots fired by hand at the spot hit. The glow is made of
particles, so it shows on the lowest graphics.

## The tank's model

A Škoda T-17 whose shape was designed for the game in Sprocket.
`tools/sprocket_plates.py` takes only the plates out of the blueprint, into
`tools/t17_plates.json`; everything else is modelled in `blender_t17.py`, as
Sprocket's own parts must not be shipped. A blueprint has flat facets only, so
the script rounds the turret and mantlet, which are castings.

Its looks tell its story ([characters.md](characters.md)): a very long gun with
rings for old kills, craters and gouges torn down to the steel, welded patches,
fir boughs and nets, and bad eyes: boarded and clouded sights, and a cracked
telescope with a second lens wired on before it. The spotter, a Škoda MU-6 also
designed in Sprocket, copies its paint and boughs, but is hardly scratched and has
a clear pair of trench glasses. `blender_tank.py` holds what both share. `blender_battle.py` pushes the
damage into the plates and marks it for the bake.

The measures of the running gear stand in both the scripts and `tracks.rs`.

## The tracks (`hunters/tracks.rs`)

The model holds one link. The game lays copies along each belt: the outline
round the sprocket, idler and road wheels, lying on its rollers above, is
worked out from where the wheels are now, the links stand on it at even gaps,
and they move along by how far that track has run. Nothing is simulated, so the
tracks cost only their transforms, and only near the camera.

## The helicopter (`hunters/heli.rs`)

The transmitter ([utilities.md](utilities.md)) calls it, as a `Caller`: a
boss until it has been shot down, then a friend. How it comes is in
`heli/arrive.rs`, what it fires in `heli/fire.rs`.

It circles its mark with the belly gun firing in bursts, and between that
flies straight at it on a run of rockets, which fall in a string along the
way. It holds its height over the ground ahead, leans the way it pulls, and
has a lamp at night. Shot down, it spins to the ground and blows up.

The boss is after the player and stays until one of them is beaten or the
player gets far away. Below half health it runs in more often. It shows in
`BossFight`.

The friend stays `STAYS` seconds. It has no `Plated` and no collisions;
only enemy rounds aimed up at it hit it (`Shootable`), such as those of the machine
guns of the wrecks ([reefs.md](reefs.md)) and the armoured train
([railways.md](railways.md)). After `ENDURES` damage it has to leave. `heli::mark` picks whom it is after: the raider or tank
nearest the player, or any part of a boss whose fight is on, never a train
left alone. A boss counts from farther off than raiders do, and its own hull
does not block the view of it (`hunters::sees`). Its rounds hit what the player's
own would, with damage of their own (`weapons/support.rs`).
