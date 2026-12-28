# Racing (`gameplay/race.rs`)

`GameMode::Race` runs one `Challenge` at a time, without enemies, shops or
saving; guns and damage only where the kind (`race/kinds.rs`) has them.
`race/challenges.rs` lists the premade ones (`CHALLENGES`), one of each kind
that has rules of its own. A challenge fixes the world's seed, the kind, the
course's length, the weather and hour, the number of rivals and the car: a
given build with its utilities, one of the four models as the player picks, or
the player's own from the garage.

The player's own race can be of any kind (`custom_of`): it is the premade one
in another world, and the race screen shows only the choices its kind leaves
open (`fixed_length`, `has_rivals`, `brings_car`). Where a world has no course
for it, the screen tries others (`SeekWorld`), unless the player typed the
world's number.

- **Timed run**: along a road, against a clock every gate tops up.
- **Cross-country**: to one far gate, whichever way the player likes. `Land`
  says what lies between: land no straight line crosses, a drop to a finish
  well inland, or the strait the Spires stand in.
- **Road race**: along a road through every gate, for a place.
- **Circuit**: laps of a loop of roads, for a place. The world has its places
  in a ring (`Places::Ring`); `Course::circuit` repeats the loop's points for
  each lap, so nothing else needs to know that it comes round again.
- **Last car**: the same loop, but every `CUT` seconds the last car is out.
  It stays on the road where it stopped, also when its land is loaded anew.

- **Downhill** (`race/switchback.rs`): from a forecast station down its
  climb (`RoadMap::climb`), with a gate at every hairpin. The course
  `cuts`: a car that drops down the slope counts from the stretch it lands on.
- **Glide** and **Coast** (`race/summit.rs`): from a forecast station down on
  wings, lost at the fourth touch of the ground (a long roll counts as more),
  or down on wheels without an engine (`EngineCut`), with a winch, by the
  way with the fewest trees.
- **Skips** (`race/skips.rs`): off the Reefs' brow and through gates at sea,
  close by the rocks, skipping off the water (`car/skim.rs`), where steering
  turns the way at each skip. A sunk car is thrown out from the last gate.
- **Armed** (`race/armed.rs`): a road race with guns (`RaceKind::armed`), the
  player's from the garage. Rivals are `Plated` with endless health; enough
  hits in a short time spin a car, the player's too, and stop its engine.
- **Relay** (`race/relay.rs`): a road race in three cars. Gates at a third and
  at two thirds of the way swap the player's car, and rivals change there too.
- **Journey** (`race/journey.rs`): a long road race on which the hour and the
  weather follow the way through the night. It ends at the edge of a town that
  lies straight ahead, and goes around all others
  (`RoadMap::way_around_towns`).
- **Rails** (`race/rails.rs`, `race/chase.rs`): beside a train, on its roof,
  or on the tracks before one. The one behind is faster than any car; levers
  the car rams (`race/levers.rs`) hold it up, longer the worse they stand,
  and the last derails it.
- **Duel** (`race/duel.rs`): over a swamp against a ghost that goes straight.
  Once beaten it drives the player's best run, kept in `shadow.txt`.
- **Spotlight** (`race/spotlight.rs`): after a helicopter's searchlight at
  night. `Race::left` is the darkness left and the medals go by what was
  used. The course is `hidden`: no map or arrow gives it away. Where roads
  meet (`Course::forks`) the light slows and waits past the turn; it never
  strays toward water, and it slows for a car left behind and hurries after
  one ahead. Of the roads tried, one without sharp turns at junctions is
  taken. Four more helicopters search ahead, and up to three warships in the
  bay (`berth`) sweep the shore with their searchlights (`ships::Seeks`) and
  are heard from there. Out of time, those find the car and shoot until they hit,
  while the light goes on to the finish, which still counts until then.
- **Tank** (`race/soldier.rs`): from the hunters' tank, without its spotter.
  It waits up the road, only finds the range at first, and then comes after the
  car (`hunters/chase.rs`), moving up unseen when left far behind. Among
  trees, where a car cannot dodge, it shoots slower and wider. The rivals are
  only there to be shot (`Challenge::ranked`): it aims at one when a hill or
  thick wood hides the player, two shells in a row at most, and now and then
  while it finds the range.
- **Hounds** (`race/hounds.rs`): before six raiders, lost when boxed in. They
  lunge at where the car will be, and blow up when they hit something hard.
- **Signal** (`race/signal.rs`): along the sea road between two fleets. They
  shell each other, more often than not hitting rocks and shore, and now and
  then shells come down on the road, in no fixed pattern (`fall`), about where
  the car will be. Their
  searchlights stay off the car.
- **No brakes** (`race/no_brakes.rs`): by road above a rising least speed.
  The route turns off sharply at one place after the other (`turning_off`),
  and of those a clean drive can take that fast the one that asks the most is
  chosen, with gates close enough together that corners cannot be cut.
- **Harvest** (`race/harvest.rs`): about farmland with no finish and no clock,
  until enough of it is ruined. `Knocked`, which `topple` sends for every
  prop, counts toward it, more in a quick row, whether the car did it or the
  raiders who guard the farm (`race/hounds.rs`) and hurt the car by ramming
  it. Medals go by how whole the car is.

In the kinds that can wreck the car (`RaceKind::harms`) `race/shelled.rs` does
the damage and the HUD shows durability. On road courses the sea puts the car
back on the road. Starting over sends `Regrow`, which loads the land anew with
nothing gone; the countdown waits for it and for the roads of the Spires.
Most cars that races bring are put together from car parts
(`race/designs.rs`); their driving levels are the race's own.

These rules run before `run_race`, tell the player things through
`Race::note`, and end a race by setting `Race::verdict`.

A car is given, the player's own, or picked from the whole models, all tuned
alike (`RaceCar::Picked`, `RacePick`).

The race screen shows the whole course on a map (`race/sketch.rs`). Those of
the premade races ship in `assets/ui/races/`, with their length, medal times
and heights beside them as text (`race/facts.rs`): draw them again with
`examples/race_maps.rs` after changing a race or the land. The map of a custom
race is worked out in the background, and says beforehand if there is no
course.

To add a challenge, add it to `CHALLENGES` with its strings
(`race.<id>.*`). Give it a seed of its own, chosen by comparing the courses
many seeds give, so no two share a map. The course follows from the seed, so
a change to terrain or road generation moves it. The custom race's seed can
be typed, and `RaceWorlds` keeps the last ones raced in `worlds.txt`.

## Running one

`RaceEntry` holds what the race screen picked. While the world loads,
`course::plan` searches the seed on the async pool: road courses follow the
road network from place to place, cross-country ones are judged by the land
between. The loading bar gives this most of its length and follows how far
the search has come. `Race` then goes through its `RacePhase`s: the grid, where cars are
held for the countdown and utilities do not answer, the race, and its outcome, where the UI opens
`UiLayer::RaceResult`.

Reset (`race/trail.rs`) puts the car back where it last drove on the course,
and one place further back when pressed again there. Places are only noted on
the ground, and on a road only near its middle and short of the next gate, so
flying or cutting ahead and resetting gains nothing.

Gates (`race/gates.rs`) are put together from the parts in
`props/race-gate.glb`, as many spans as the gate is wide; the next one's
lights glow. Shots and the player's car break the two that show; the race and
the beam do not need them, and rivals pass through the posts.

The way is shown by the road's own arrows, a large arrow on the HUD
(`Race::way`, `ui/way_arrow.rs`: always across country, on a road only when
the car is off it; it is drawn on the interface so motion blur and TAA leave
it sharp), and the minimap. `race/map.rs` paints the land around the course once on
the task pool; `ui/minimap.rs` turns it heading up with the course, the
rivals and the next gate, which waits at the rim while it is out of reach.

Target times come from `Course::par`, a clean drive at the challenge's
`reference_speed` through the bends; `MEDAL_TIMES` and `ALLOWANCE` are
multiples of it. Race places earn the medals where there are rivals.
`RaceRecords` keeps the best time and medal per challenge and seed in
`records.txt`, so a challenge moved to another world starts afresh.

## Rivals (`race/rivals.rs`)

What a rival drives follows from the race, never from the player's car
(`Challenge::rival_build`). Rivals pass others, the player included, on the
side with room, or fall in behind (`way_past`).

A `Rival` is a position along the course. Near the player it drives a real
car (`AiCar`) after the course's line, each a little faster than the one
behind, easing off ahead of the player and pushing on behind. Where the land
is not loaded it only moves along the course; one that is stuck, tipped over
or lost is set back on it. Rivals do not plan around the player or each other.
On a short course to be cut across they ease off more, and trucks stay out.

How every car did, the rivals' too, goes into `drives.txt` at the end of each
race (`race/ledger.rs`); `tools/car_stats.py` sums it up for balancing.
