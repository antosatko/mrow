# Railways

Double-tracked lines join neighbouring towns. The terrain lays them before
its roads (`gameplay/terrain/railways/`); `gameplay/railways.rs` builds the
track and runs the trains.

## Which towns (`network.rs`)

Each town cell's town goes on to one in a neighbouring cell by a fixed rule,
passing over at most one cell without a town, so lines form chains. Before
that, a cheap scout over the broad land alone rules out pairs the sea or
mountains keep apart. A town left with neither a line in nor one on asks
its neighbours for a free end. Most towns get a line; some stay without one
because every way out is out of proportion.

## Stations (`stops.rs`)

A station stands on level, dry ground just outside its town, away from the
roads into it, turned the way its lines run, and only where a line can
leave it. A road out of a town runs straight for a while before it may turn,
so no yard may lie within 100 m ahead of a way out: that keeps platforms
clear of level crossings. The yard is levelled.
`gameplay/places/layout/rail_station.rs` holds the station's colliders, which
match the model of `tools/blender_railway.py`.
Lamps, fences and name boards on the platforms are fixtures
([fixtures.md](fixtures.md)) a car knocks over; the posts of the canopy are
solid.

## Finding the way (`route.rs`, `line.rs`)

An A* search on a 32 m lattice with 16 headings carries the height of the
rails along. They climb at most 3 %, so the search knows the bank or cut
each metre needs; earthworks, viaducts, tunnels, rivers and the sea are
dear, and a line that costs more than four times its length is given up.
It turns one heading at a time and runs straight in between; smoothed, no
curve is tighter than about 260 m. `line.rs` evens out the heights, puts
decks over water and wherever the rails lie over 9 m above the land, and
bores tunnels as for roads.

A line is made of road points, so `bed.rs` shapes the ground under it as
under a road. `RailwayMap::on` gives what is on a 64 m cell.

## Meeting roads (`crossings.rs`)

Roads are routed after the lines. Being close to one is dear and a
station's yard far dearer, so roads cross seldom. Heading along
the track, turning near it, or meeting it beside a river costs far more than
heading squarely across on dry ground, and
`profile.rs` keeps the road straight where it crosses, so it does so at a wide
angle. Railings stop short of the track. At a
crossing the road comes to the height of the rails and leans with them where
the line climbs (`RoadPoint::tilt`); under a viaduct it dips
if it must, and over a tunnel it keeps off the roof. A sign stands on the
right of the road each way, and striped posts a car knocks over on both
sides (`terrain/fixtures/place.rs`). `gameplay/railways/crossing.rs` lays
concrete panels between and beside the rails, and paints a stop line, a
solid middle line and a cross on the lane before them. Crossings have no
barriers and their lamps do not flash.

## Track and trains (`gameplay/railways/`)

`track.rs` sweeps ballast, sleepers and rails along the line, chunk by
chunk; only the ballast and the buffers at a line's end are solid.
Viaducts come from `bridges.rs` and tunnels from `tunnels.rs`.

Two trains run on each line (`trains.rs`), one per track, back and forth
with a stop at each end. Where one is depends only on the clock, so trains
out of sight cost nothing: carriages are spawned as they come within the
view distance. They are kinematic bodies given the speed that takes them to
their place, so they shove the car aside, and a car on a train's roof
drives relative to it.

The track is uneven: `uneven` in `trains.rs` lifts and leans carriages by where
on the line their bogies are, so its swells run down a passing train as a
wave. It fades out at the platforms, and the rails are drawn straight. `tune`
has `train-rise` (m), `train-swell` (length in m) and `train-lean` (radians).

## The station clock and the armoured train

A clock hangs in each station's gable, shows the hour and breaks when shot
(`gameplay/places/clock.rs`). In Adventure, as a hint, it is wired to a red box
by the door whose lamp blinks with its loud ticking, and it runs backwards
(`places/fuse.rs`); the lamp goes dark once the clock is broken. `Visits::stopped` keeps it broken until the next
day. In Adventure, breaking one calls the Legion's armoured train
(`railways/armoured.rs`). It comes in off one line, slows at the platforms and
goes on down the railway; from the end of a railway it goes back the way it
came, so a station with a line to one side only will do (`railways/route.rs`).
Left alone it drives by. Once shot at it slows down, trains its turrets,
mortar and machine guns on the player (`armoured/guns.rs`), and counts as a
boss. Its machine guns turn on the player's helicopter first when it is near. Its two turret cars carry a T-34's turret and, tougher, a KV-1's.

Every other train on those lines panics (`trains::Cleared`): it leaves its
timetable, whistles and flees from the station, or before the armoured train
if they share a track, until it is out of sight and gone. The armoured train
waits only for one that stands in its way. The timetable is back once the
raid is over and they have gone.

Each wagon is `Plated` (`bosses.rs`) and falls silent once broken, for scrap.
Its armour holds off most of a blast (`BlastArmour`): only direct hits do full
damage.
Without its engine the train stands still; the engine is weakest while its
vents stand open. The engineers' wagon beside it has no guns; while it is
whole it gets broken wagons going again, one at a time and with part of their
health (`armoured/engineers.rs`). A wagon pays only the first time it breaks.

The train gives up once every armed wagon is broken at the same time, whatever
is left of the engine and the engineers; the health bar counts the armed ones
only. It then stops, pays scrap and two upgrades, and a car that pulls up at
the engineers' wagon, wrecked or not, can take their `RepairKit`
([utilities.md](utilities.md)). It is over too when the train or the player
gets away. Until then, or until the kit is taken, a save keeps where it is
and what is left of it (`armoured/saved.rs`), so loading brings it back; the
other trains have then already gone.

## Cost

Everything is found on demand and kept. The survey on the loading screen
(`terrain/survey.rs`) lays out the towns lines may ask about side by side,
as those take far longer than the searches. `tp railway` goes to the nearest
station, `tp junction` to one with lines both ways, and map exports draw lines as black and white dashes.
