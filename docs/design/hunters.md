# Hunters: the tank, its spotter and the helicopter (`gameplay/hunters.rs`)

A tank with its spotter, and a helicopter, hunt the player away from the places
raiders hold, in Survival only and one of each at a time. `Prowl` counts the driving until the tank
comes again, and `enemies off` stops it; the helicopter comes only when the
transmitter calls it. The console's `spawn tank` and `spawn heli` order one.
Each is a kinematic body that places itself every physics
step (`railways::shove`, so it pushes the car as a train does), carries
`Plated` (`bosses.rs`) to be shot at, and pays scrap and an upgrade.
`Hunter::fighting` says whether it is after the player, for the music, and
`Hunter::music` which.

`tools/blender_t17.py`, `blender_mu6.py` and `blender_hunters.py` build them in `assets/hunters/`; the game finds the moving nodes by name.

## The tank (`hunters/tank.rs`)

It appears 110 to 240 m off where `woodiness` is high, and picks goals in the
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
again. On the prowl it trails the tank; on the hunt it stands between the tank
and the player, off the line of fire, and it fights on alone if the tank dies.

Its turret has a machine gun, and the two in its hull fire only at what is
nearly straight ahead. When the tank or it has been hurt it throws smoke before
it. `hunters/smoke.rs` hides what is behind the cloud from the player's auto
aim and from the hunters' own eyes. While the player is near it drops
`HostileMine`s behind it, a few at a time; shooting one sets it off.

## To do: the red reflector

Not built yet. The tank gets a red searchlight on its mantlet, so it turns and
tips with the gun, and fights from behind smoke with the spotter's help:

- **Sight:** the beam lets the tank see the player through a smoke screen. Now
  smoke blinds the hunters as well (`hides` in `hunters/smoke.rs`). Without the
  beam on the player, or with the spotter still in smoke, that stays so.
- **Tactics:** in a fight both try to open up the distance to the player. They
  work together to block its view with smoke, and shoot from range. Now smoke
  only comes once one of them is hurt, and the spotter closes in.
- **Counterplay:** the beam shows in the smoke, and leads back to the tank. The
  player can fire blind along it and hit. Auto aim stays blocked by the smoke.

It needs the lamp in `tools/blender_t17.py` and a new bake, a beam that glows in
smoke and shows on the lowest graphics too, and the tactics in `tank.rs` and
`spotter.rs`.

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
