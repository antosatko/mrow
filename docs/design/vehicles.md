# Vehicles and durability

## Models and builds (`gameplay/vehicle.rs`)

`VehicleModel` lists the cars (Hatchback, Rally, Truck). Each `VehicleSpec`
gives a body (mass, size, wheel radius, paint), a `(low, high)` level range
per `Stat` (Power, Top speed, Grip, Handling, Armor, Energy, Gunnery, on a
1–10 scale), a budget of upgrade points, and the positions of the gun
([weapons.md](weapons.md)) and the back utility ([utilities.md](utilities.md)). Levels above a range's low end cost one point each.
`VehicleBuild` (a resource) is the chosen model and levels;
`VehicleBuild::stock` spreads the budget evenly, and `tuning()` turns a build
into the running `CarTuning` resource; `weapon_tuning()` turns Energy and
Gunnery into `WeaponTuning`. Engine, brakes, and suspension scale
with mass. To add a model, add a variant, its `spec`, and its strings.

The garage (`AppState::Garage`, before Loading) edits the build in
`GameSetup` for the mode about to start, showing only the stats that matter
in it: one slider per stat whose range is the model's range, plus −/+
buttons for single levels, and rows of tabs pick the gun and the first utility. A drag past the budget stops at what is
affordable and the slider snaps back. Loading a save replaces the build with the saved one.

## Game modes (`gameplay/mode.rs`)

`GameMode` says what each mode has (weapons, enemies, trade, damage, saving);
systems ask it instead of testing for a mode. Survival has everything, and
`DriveRules` (saved) set its threat and weather. Races are in
[racing.md](racing.md).

Zen is for free exploration. When it loads, the build is `maxed()` (every stat
at level 10, past the model's ranges and budget), the car has no gun, the
player owns every peaceful utility, and `CarTuning::zen` adds downforce, grip, and climbable slopes.
No enemies spawn, no hit damages the car, knocked props do not slow it, and
it passes through places' `Structure` colliders: the contact hook drops
those contacts and the wheel rays skip them. The mode is saved with the
game (`mode zen`), and loading re-maxes the build.

The car's look is `assets/vehicles/<model key>.glb` when it exists
(`car/visual.rs`), else boxes. The body mesh is drawn in car space, wheels
are scaled by the wheel radius, and enemies use the file's darker paint.
The shipped models come from mint.gg through `tools/blender_cars.py`, which
cuts the wheels out of each body and prints the `axle` and `wheel_radius`
that put the wheels in its arches; `VehicleSpec` holds those values.

## Durability (`gameplay/car/damage.rs`)

`CarDamage` tracks durability, whose maximum comes from Armor. Only two
things send a `CarHit`: knocking over a tree or rock (the speed it cost,
less 1 m/s, so saplings are free) and touching down from a long fall
(vertical speed above `SAFE_LANDING`, about 9 m). The ground does no other
damage, so rough terrain and scrapes never wear the car down. Damage is
divided by a toughness that grows with Armor. Damage
lowers engine force, down to `WORN_ENGINE` of full. At zero the engine
stops and `CarWrecked` is sent; the UI opens the `UiLayer::Wrecked`
game-over window, which only its buttons close: try again from the most
recent save (or restart with the same car), new game (garage), or main
menu. A wrecked car is never saved, and a new drive is autosaved as soon as play
begins, so "try again" never lands in an older world.

Saves store the build and durability share (version 2 on); version 1 saves
load with the stock hatchback at full durability. Saves before version 3
have five stats; Energy and Gunnery load at the model's lowest level.
