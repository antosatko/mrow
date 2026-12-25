# Enemies

## Enemy cars (`gameplay/enemies.rs`)

An enemy drives any of the vehicle models: `car::spawn_ai_car` builds the
body, wheels and meshes (in dark paint) of a `CarMake`, the model with its
stock tuning, and the same raycast-wheel physics drives every `AiCar` from
its own `CarControls`. Physics, visuals, engine sound and gun mount all read
the `CarMake`, never the player's `CarTuning`; race rivals carry the player's
as theirs. AI cars get more tire friction and full grip front and rear, so
they hold their line instead of sliding; they take no landing damage and do
not shake the camera. Their wheels carry `AiWheel`, which keeps them out of
the player's telemetry, praise, skid marks and dust. A truck takes about
twice the damage of a hatchback, a buggy three quarters of it.

## Guards (`enemies/guards.rs`)

Raiders only appear at places of interest. Every half second `post_guards`
looks round the player, only where chunks are loaded, for places, and draws
from the place's seed and the day whether it is held (`garrison`: chance and
number by `SiteKind`; one more for every four threat levels, up to three).
Its guards appear one at a time, 85 to 300 m from the player, on a clear spot
of the yard or beside the middle of a street. They stand (`Mood::Watching`)
until they see the player within 95 m, hear them within 28 m, or are shot at
(`rouse`). Fog and rain shorten what they see and rain what they hear
(`Look::sight`, `Look::hearing` in `weather.rs`), and gunners hold their fire
at what the weather hides. One that wakes calls the others within 90 m. They hunt until the
player is 190 m past the edge of their place, then drive home. Guards too far
off, or whose chunk streams out, are taken away and come back with the place.

`Posts` counts who is left at each place. Killing the last pays extra scrap
and notes the place in `Visits::cleared` (saved), which keeps it empty until
the next in-game day. The console's `spawn` sends raiders without a place,
who always hunt; `enemies off` stops new guards.

## Sieges (`enemies/siege.rs`)

On about a third of days a town the player has not saved yet is `due` a siege
instead of guards. `lay_siege` starts it as the player drives in: three waves
come in along the streets, each raider with a `Home` by the market marked
`siege`, so they drive there as guards drive home and hunt the player once
they notice them. Those at the market who are not hunting wear down the
town's hold. While the market is too far from the player for raiders to be
there, the wave's raiders count as being at it.

- Every wave beaten: scrap, and the town's shops charge a quarter less for
  good (`Visits::rescued`, `Place::price`).
- The hold gone, or the player far away: the raiders stay as guards and the
  shops are shut for the day (`Visits::sacked`, `Place::shut`).

A siege is not saved. One is due by the town's seed and the day, so a game
loaded that day has it start over. The console's `siege` starts one in any
town.

## Ambush music (`enemies/ambush.rs`)

While a raider within 130 m or a hunter ([hunters.md](hunters.md)) is after
the player, `Score` plays `Movement::Ambush`, or a hunter's own version of it
(`Tank`, `Heli`), which also takes over from the raiders'; it returns to `Calm` after six
quiet seconds. It leaves the music of the big fights alone.

## Driving (`enemies/drive.rs`, `enemies/route.rs`)

In a town an enemy follows the streets (`Town::way`, looked up again about
once a second), slowing for corners, until it sees the player within 26 m;
then it closes to about 11 m, since there is no room to ride alongside.
Elsewhere it chases from afar and, once close, rides alongside 9 to 18 m off,
picking the nearest way that rays find clear of walls (`route::around`). It
steers toward the drier side when the sea is ahead, slows for sharp turns,
reverses out when stuck, is put back on its wheels after rolling, and knocks
over props it drives into.

Enemy bodies sit on the `Prop` layer (colliding with the ground, the
player, each other and wrecks), so every weapon's casts find them.
`weapons::Targets` treats an enemy like a prop (stone impact effects) and
sends `EnemyDamage`; at zero health the car is thrown up and over and rolls
on undriven for a few seconds, still solid to other cars.

## Guns and upgrades (`weapons/hostile.rs`, `enemies/gunner.rs`)

Each enemy carries one of the player's turret models, picked at random, on
its car's gun mount, built and fired by the same
code (`weapons/model.rs`, `weapons/firing.rs`). Every 60 s of driving
raises the threat level, and each new enemy's gun has one random upgrade
per level (up to 8) fitted into its socket tree (`hostile_build`), which
changes the gun as it would the player's. Enemy turrets are nerfed: three
times the interval between shots, much wider spread, slower rounds, half
the recoil, slow traverse, a further cut for the heavy guns
(`hostile::heavy_nerf`), no Sweep beam, and their rounds carry none of
the upgrades' effects where they land. They need no reactor energy.

Their rounds are `Hostile`: they fly in `weapons/hostile.rs`, hit only the
ground and the player's car, and pass a hundredth of their damage on as a
`CarHit` impact (bursts hit the car anywhere in their radius); the enemy
railgun's beam stops at the ground or the car. The gunner aims at the
player with half the lead needed and fires in the turret's own pattern
(machine-gun bursts, held railgun charges, single shots), only while
hunting, within reach and, but for mortars, in sight. Each enemy has 15% more health per upgrade. A wreck pays
`Scrap` (more per upgrade on its gun) and about one in ten with upgrades
leaves one of them to the `Armory`; a lucky cat raises both.
