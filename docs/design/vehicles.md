# Vehicles and durability

## Models and builds (`gameplay/vehicle.rs`)

`VehicleModel` lists the cars (Hatchback, Rally, Truck, Buggy). Each `VehicleSpec`
gives a body (mass, size, wheel radius, paint), a `(low, high)` level range
per `Stat` (Power, Top speed, Grip, Handling, Armor, Energy, Gunnery, on a
1–10 scale), a budget of upgrade points, and the positions of the gun
([weapons.md](weapons.md)) and the back utility ([utilities.md](utilities.md)). Levels above a range's low end cost one point each.
`VehicleBuild` (a resource) is the chosen model and levels;
`VehicleBuild::stock` spreads the budget evenly, and `tuning()` turns a build
into the running `CarTuning` resource; `weapon_tuning()` turns Energy and
Gunnery into `WeaponTuning`. Engine, brakes, and suspension scale
with mass. `VehicleSpec::off_road` gives back a share of the hold that loose
ground and steep slopes take, and of the drag of soft ground; only the buggy
has any. To add a model, add a variant, its `spec`, and its strings, and
follow the compiler to its lamps, engine sound and toughness as a raider.

The buggy is the lightest, pulls hardest, is by far the quickest through mud
and slides back least on the steepest slopes, but even at its best it takes
less than a plain hatchback does. Raiders drive it too, with the least health
of all. Its engine plays the rally car's recordings lower
(`audio/engine/voice.rs`).

The garage (`AppState::Garage`, before Loading) edits the build in
`GameSetup` for the mode about to start, showing only the stats that matter
in it: a bar of levels per stat, with what the level comes to on this car. A
click on a level, or the −/+ buttons, moves the stat as far as the model's
range and the budget allow. `GameSetup` keeps one build per mode, so a car
picked for one is not taken into another. The gun, the first utility and the
drive's rules have pages of their own (`ui/garage.rs`), beside the car's
picture. Loading a save replaces the build with the saved one.

In modes with parts (`GameMode::has_parts`, Adventure) the car is a hatchback
put together from parts, which alone set its stats: `VehicleBuild::custom`,
see [car-parts.md](car-parts.md). Its garage has the part and paint editor in
place of the models and points. The console can still swap in another model;
fitting a part to one swaps the hatchback back.

The console's `car <model>` swaps the car being driven (`car/swap.rs`): it
despawns the car with all that hangs on it and spawns a stock one (maxed in
Zen) in its place, at the same speed and share of durability. Whatever
decorates the car must therefore follow from resources when a `Car` appears,
not only when a drive starts. Races refuse it.

## Game modes (`gameplay/mode.rs`)

`GameMode` says what each mode has (weapons, enemies, trade, damage, saving);
systems ask it instead of testing for a mode. Adventure has everything, and
`DriveRules` (saved) set its threat and weather. Races are in
[racing.md](racing.md).

Zen is for free exploration. When it loads, the build is `maxed()` (every stat
at level 10, past the model's ranges and budget), the car has no gun, the
player owns every peaceful utility, and `CarTuning::zen` adds downforce, grip, and climbable slopes.
No enemies spawn and no hit damages the car, but it collides with everything as
in any other mode. The mode is saved with the
game (`mode zen`), and loading re-maxes the build.

The car's look is `assets/vehicles/<model key>.glb` when it exists
(`car/visual.rs`), else boxes. The body mesh is drawn in car space, wheels
are scaled by the wheel radius, and enemies use the file's darker paint.
`tools/blender_vehicles.py` builds the shipped models around the `axle`,
`wheel_radius` and body size of `VehicleSpec`; change both together.

## Durability (`gameplay/car/damage.rs`)

`CarDamage` tracks durability, whose maximum comes from Armor. Of the
world, mainly two things send a `CarHit`: knocking over a tree or rock (the speed it cost,
less 1 m/s, so saplings are free) and touching down from a long fall
(vertical speed above `SAFE_LANDING`, about 9 m). The ground does no other
damage, so rough terrain and scrapes never wear the car down. Enemies' fire sends
one too. Each says who dealt it (`Blow`): the world's hurt less than enemies',
at `WORLD_DAMAGE` and `ENEMY_DAMAGE` a unit. It can also say that it was an
explosion and where it came from, for the [hit flashes](driving.md). Damage is
divided by a toughness that grows with Armor. Damage
lowers engine force, down to `WORN_ENGINE` of full. At zero the engine
stops and `CarWrecked` is sent; the UI opens the `UiLayer::Wrecked`
game-over window, which only its buttons close: try again from the most
recent save (or restart with the same car), new game (garage), or main
menu. A wrecked car is never saved, and a drive is autosaved as soon as play
begins and as it goes on, so "try again" never lands in an older world.

Saves store the build and durability share (version 2 on); version 1 saves
load with the stock hatchback at full durability. Saves before version 3
have five stats; Energy and Gunnery load at the model's lowest level.
Version 11 adds `part` and `paint` lines; an older Adventure save
loads with the all-stock hatchback.
