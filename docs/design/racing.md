# Racing (`gameplay/race.rs`)

`GameMode::Race` runs one `Challenge` at a time, without guns, enemies,
damage, shops or saving. `race/challenges.rs` lists them (`CHALLENGES`) next
to the custom race the player sets up. A challenge fixes the world's seed, the
kind (`RaceKind`), the course's length, the weather, the number of rivals and
the car: a given build with its utilities, or the player's own
(`GameSetup::build`), with or without a utility.

- **Timed run**: along a road, against a clock every gate tops up.
- **Cross-country**: to one far gate, whichever way the player likes. `Land`
  asks for a drop or a strait in the way.
- **Road race**: along a road through every gate, for a place.

To add a challenge, add it to `CHALLENGES` with its strings
(`race.challenge.<id>.*`). Its course follows from the seed, so a change to
terrain or road generation moves it; records stay.

## Running one

`RaceEntry` holds what the race screen picked. While the world loads,
`course::plan` searches the seed on the async pool: road courses follow the
road network from place to place, cross-country ones are judged by the land
between. `Race` then goes through its `RacePhase`s: the grid, where cars are
held for the countdown, the race, and its outcome, where the UI opens
`UiLayer::RaceResult`. Reset puts the car back at the last gate passed.

Target times come from `Course::par`, a clean drive at the challenge's
`reference_speed` through the bends; `MEDAL_TIMES` and `ALLOWANCE` are
multiples of it. Race places earn the medals where there are rivals.
`RaceRecords` keeps the best time and medal per challenge in `records.txt`.

## Rivals (`race/rivals.rs`)

A `Rival` is a position along the course. Near the player it drives a real
car (`AiCar`) after the course's line, each a little faster than the one
behind, easing off ahead of the player and pushing on behind. Where the land
is not loaded it only moves along the course; one that is stuck, tipped over
or lost is set back on it. Rivals do not plan around the player or each other.
