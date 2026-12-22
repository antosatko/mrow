# Enemies

## Enemy cars (`gameplay/enemies.rs`, `enemies/drive.rs`)

Enemies are the player's own car: `car::spawn_ai_car` builds the same body,
wheels and meshes (in dark paint) from the player's `CarTuning`, and the
same raycast-wheel physics drives every `AiCar` from its own `CarControls`.
AI cars get more tire friction and full grip front and rear, so they hold
their line instead of sliding; they take no landing damage and do not
shake the camera. Their wheels carry `AiWheel`, which keeps them out of the
player's telemetry, praise, skid marks and dust.

They arrive about 90 m from the player: the first 10 s into a drive, then
every 14 s, 1.5 s sooner per threat level down to every 5 s (at most 3
plus the threat level alive, capped at 8). An enemy is placed only on dry,
fairly flat ground whose terrain chunk (and so its collider) is loaded,
with its body at rest height above the highest ground under it, so it
lands without bouncing; one whose chunk streams out is removed. The driver
chases the player from afar and, once close, rides alongside 9–18 m off
to one side. It steers toward the drier side when the sea is ahead, slows
for sharp turns, reverses out when stuck, is put back on its wheels after
rolling, and knocks over props it drives into. Enemies past 260 m give up.
They are not saved; a new or loaded drive starts at threat 0.

Enemy bodies sit on the `Prop` layer (colliding with the ground, the
player, each other and wrecks), so every weapon's casts find them.
`weapons::Targets` treats an enemy like a prop (stone impact effects) and
sends `EnemyDamage`; at zero health the car is thrown up and over and rolls
on undriven for a few seconds, still solid to other cars.

## Guns and upgrades (`weapons/hostile.rs`, `enemies/gunner.rs`)

Each enemy carries one of the player's turret models, picked at random, on
the gun mount of the player's vehicle model, built and fired by the same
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
(machine-gun bursts, held railgun charges, single shots), only within
reach. Each enemy has 15% more health per upgrade. A wreck pays
`Scrap` (more per upgrade on its gun) and about one in ten with upgrades
leaves one of them to the `Armory`; a lucky cat raises both.
