# Racing (`gameplay/race.rs`)

`GameMode::Race` runs one `Challenge` at a time, without guns, enemies,
damage, shops or saving. `race/challenges.rs` lists them (`CHALLENGES`) next
to the custom race the player sets up. A challenge fixes the world's seed, the
kind (`RaceKind`), the course's length, the weather, the number of rivals and
the car: a given build with its utilities, or the player's own
(`GameSetup::build`), with or without a utility.

- **Timed run**: along a road, against a clock every gate tops up.
- **Cross-country**: to one far gate, whichever way the player likes. `Land`
  says what lies between: land no straight line crosses, a drop to a finish
  well inland, or the strait the Spires stand in.
- **Road race**: along a road through every gate, for a place.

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

A `Rival` is a position along the course. Near the player it drives a real
car (`AiCar`) after the course's line, each a little faster than the one
behind, easing off ahead of the player and pushing on behind. Where the land
is not loaded it only moves along the course; one that is stuck, tipped over
or lost is set back on it. Rivals do not plan around the player or each other.
