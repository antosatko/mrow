# Hunters: the tank and the helicopter (`gameplay/hunters.rs`)

Two enemies hunt the player away from the places raiders hold, in Survival
only and one of each at a time. `Prowl` counts the driving until the tank
comes again, and `enemies off` stops it; the helicopter comes only when the
transmitter calls it. The console's `spawn tank` and `spawn heli` order one.
Each is a kinematic body that places itself every physics
step (`railways::shove`, so it pushes the car as a train does), carries
`Plated` (`bosses.rs`) to be shot at, and pays scrap and an upgrade.
`Hunter::fighting` says whether it is after the player, for the music, and
`Hunter::music` which.

`tools/blender_hunters.py` builds `assets/hunters/*.glb`; the game finds the
moving nodes by name.

## The tank (`hunters/tank.rs`)

It appears 110 to 240 m off where `woodiness` is high, and picks goals in the
woods. Its engine and tracks (`Drone`s) carry far, so the player hears it
before seeing it: it wears fir boughs over its paint.

Its crew sees little: only the way the turret looks, less far among trees and at
night, though it hears an engine close by and feels being shot at.
It hunts on for `MEMORY` seconds after it lost the player, still from the
woods. The gun fires `Bombard` shells, the coaxial gun ordinary hostile
rounds when near.

`tank/drive.rs` drives it: a ray under every road wheel gives the plane it
stands on and each wheel's rise, and it topples the trees in its way that are
not `sturdy`. A second system writes the body's place, since rays read
those of all bodies. Killed, it burns and its turret flies off.

## Its tracks (`hunters/tracks.rs`)

The model holds one link. The game lays copies along each belt: the outline
round the sprocket, idler and road wheels is worked out from where the wheels
are now, the links stand on it at even gaps, and they move along by how far
that track has run. Nothing is simulated, so the tracks cost only their
transforms, and only near the camera.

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
