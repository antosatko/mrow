# Weapons

## The gun and loadout (`gameplay/weapons/turret.rs`)

In modes with weapons a car has one gun, on its roof
(`VehicleSpec::gun_mount`, car-local).
`Loadout` (a resource, saved) holds it as a `MountedTurret`, beside the spare
guns the player owns, each with its own upgrades. A new run starts with
`Loadout::starting(kind)`, the gun picked in the garage. `add` takes a bought
one, and `BuildRequest::Mount` puts an owned one on the car, asked for by the
designer or the Switch gun action (X); `model::spawn_turrets` then rebuilds
the turret, which cannot fire for `SWAP` seconds.

## Turret models

Each `TurretKind` has fixed behaviour, like the real weapon it is modelled
on. `TurretSpec` holds the numbers (interval, damage, pellets, muzzle speed,
gravity, lifetime, blast, spread, energy per shot, recoil impulse, elevation
limits); `weapons/firing.rs` holds the behaviour:

| Kind | Behaviour | Look |
| --- | --- | --- |
| Machine gun | Alternates two barrels, tracer rounds (every third bright), ejects brass. Each round adds heat (about 3 s of fire to full); hot barrels glow and wander, and at full heat the guns jam, venting steam, until cooled. | Twin receivers on a ring mount, jacketed barrels, ammo cans |
| Cannon | One high-explosive shell on the flat ballistic arc. A direct hit wrecks an enemy whatever its health (`RoundEffects::wrecks`), and the burst may set each tree and enemy in reach on fire (`burn::Kindle`); canister shot does neither. Big flash and smoke, the barrel recoils and the car is kicked back. | Sloped armoured turret, cupola, mantlet, long barrel with bore evacuator and muzzle brake |
| Scattergun | A cone of twelve pellets, then the pump racks and a red hull flies out. Six shells in the tube, loaded one at a time whenever fire is released (or the tube is empty). | Receiver, wooden stock and pump on a post, magazine tube, spare shells |
| Railgun | Charges while fire is held, drawing reactor energy, with arcs crackling along the rails; on release fires an instant beam that damages everything within a metre of its line and bursts where it meets the ground, all scaled by charge. A bare gun's full charge out-damages the toughest enemy. | Capacitor bank, two rails, coils that glow with charge |
| Mortar | The tube stays at a fixed angle (`MORTAR_ELEVATION`) and the shell's charge (muzzle speed, up to the spec's) is picked for the distance, so it lands on the locked enemy or, with none, on the crosshair point; a ring marks either. The tube is nearly vertical and shells fall at 30 times gravity, so they climb out of sight (over 100 m) and land in two to four seconds, trailing fire and smoke on the way down. | Baseplate, short tube with muzzle ring, bipod |

A turret is drawn from `assets/weapons/<kind>.glb`, built by
`tools/blender_guns.py`, with one mesh per moving part
(`weapons/model/files.rs`). Without the file, `weapons/model/kinds.rs` draws
it from primitives. Both share the pivots and muzzles of `gun_frame`, so
aiming and effects do not depend on the model.

Recoil impulses are applied to the car at the muzzle, so heavy guns rock it,
and every shot kicks the camera (`CameraShake::kick`). Each turret has a
muzzle `PointLight` that flashes when it fires.
To add a turret, add a variant, its `spec`, its arm in `fire_turrets`, a
model builder, and strings (`garage.turret.*`, `garage.turret_description.*`).

## Aiming and firing (`weapons.rs`)

`WeaponControls` is written in `Update` from input: the world point under
the crosshair (a ray from the gameplay camera) and the held state of
`FireMain` (left mouse, F). An input still
held from while a window was open fires nothing until released, so the
click that closes a window never shoots. Turrets turn toward the aim at the
vehicle's traverse speed. The wanted barrel direction is found level with
the world (bearing and elevation) and only then turned into the mount's
frame, so a tilted car does not skew the shot. Guns whose shells fall solve
the ballistic arc (`firing::elevation`). Weapon systems run in `GameplaySet::Simulation` and
stop while physics time is paused.

## Auto aim with a wheel (`weapons/autoaim.rs`)

Whoever drives with a steering wheel has no hand for the camera, so
`auto_aim` replaces the crosshair's point in `WeaponControls` with the nearest
enemy in range and in sight, led by its speed. It keeps to one enemy until
another is clearly nearer. The player still fires. The `auto_aim` setting
turns it off; with other devices it does nothing. The mortar locks the same
enemy, seen or not.

## Mortar auto aim (`weapons/mortar.rs`)

`MortarLock` holds the enemy nearest the crosshair within a cone, hills and
trees in the way or not; the locked enemy keeps its lock in a wider cone.
Shells fired with a lock carry a `Track`: their climb and fall stay
ballistic, and each frame their sideways speed is set so they meet the
moving enemy when they come down. Salvo, Splitter and Cluster warhead shells
keep an offset from it, which Seeker shells shrink. A shell whose enemy is
gone flies on.

## Rounds and effects (`weapons/projectile.rs`, `weapons/effects.rs`)

Rounds ray-cast their path each frame against ground and standing props and
stop at the first hit; shells with a blast radius burst there (or in the air
when spent), damaging every prop in reach. Hits add to a prop's `PropWear`;
past its toughness it topples like a prop the car ran into
(`terrain::topple`) and flies off with the turret's `knockback`. Every prop
hit sends `WeaponHit`. Impacts throw chips and dust by surface (earth, wood,
stone, water spray). Chips and casings are solid meshes; flashes, smoke,
steam, beams and explosions are particles ([particles.md](particles.md)).

## HUD (`ui/weapon_hud.rs`)

`WeaponHit` flashes a hit marker around the crosshair (red when the hit
toppled something). Firing writes `GunGauge`, shown as a slim bar
below the crosshair: heat (red when jammed), railgun charge,
shells in the tube, or reload.

## Vehicle stats

Energy and Gunnery are ordinary vehicle stats (see
[vehicles.md](vehicles.md)). `VehicleBuild::weapon_tuning` turns them into
`WeaponTuning`: reactor size and recharge (`WeaponEnergy`, shown on the HUD), turret traverse speed, and a spread multiplier.

## Enemy turrets

Enemy cars carry nerfed copies of these turrets whose rounds hit only the
player; see [enemies.md](enemies.md).

## Gun building

Upgrades fitted into a gun's socket tree change its spec and what
its rounds do; see [gun-building.md](gun-building.md).

## Saves

Saves write a `turret 0 <kind>` line (fitted
upgrades follow; see [gun-building.md](gun-building.md)).
Saves without turret lines load `Loadout::default()` (a machine gun on the
roof).
