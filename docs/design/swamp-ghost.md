# The ghost of the swamp

An Adventure event at a gathering of fireflies ([swamps.md](swamps.md)):
`gameplay/swamp.rs` and `swamp/`. `Event` holds the act that is on; `Story` is
what a save keeps. The HUD side is `ui/ghost_hud.rs`.

## Acts (`Act`)

| Act | What goes on | It ends |
| --- | --- | --- |
| Lurking | The wreck lies under the fireflies, four dark hook turrets stand in bushes or reeds around it | Hooked within 11 m of the middle or on bumping a turret; Left once all turrets are shot |
| Hooked | The hooks fly, cables hold the car, the ghost comes | Talking when it is near |
| Talking | The ghost asks for help; the drive goes on | By `Accept` or `Decline`; a shot at the ghost declines; Left once all turrets are shot |
| Fighting | The ghost rams, still with the car on the cables; shot turrets only free it | Left when the ghost has no health left; Quiet, to start over, when the car gets 240 m away |
| Errand | The cables let go and the ghost waits by its body, day and night | With the errand |
| Left | The ghost is gone and the wreck still there | When the car leaves |

From Hooked on, `Gathering::keep` holds the fireflies where they are, so dawn
cuts nothing short, and marks the body during the errand. Once the ghost is
beaten or freed they scatter; where it was only scared off, they stay. An act is not saved:
a drive loaded amid the talk or the fight finds the ghost lying in wait again.

- **Cables** (`cables.rs`) pull along the ground at the centre of mass, so they
  never tip the car. They pay out rather than break, and are reeled in until
  the wreck is within reach. `Event::held()` tells the HUD how hard the car
  strains.
- **The ghost** (`ghost.rs`) is a kinematic body that only shots find; its rams
  are worked out by distance. Its looks follow the parts it has back.
- **Looting** (`body.rs`) gives the winch and ends the story. With the ghost
  there, it begins a fight in which it hits harder, but veers, stalls after
  every other charge and loses its wheels.
- **Scared off**, it leaves its body open until the night is over, and waits
  only at other gatherings on later nights, more than 600 m away.

## Its looks (`ghost/look.rs`, `ghost/spectre.rs`)

It must read at a glance on every graphics preset. Its own material is drawn
after the ground fog, which would else veil it, and gives its brightness as
seen on screen, whatever the exposure. A bright outline and a cover over what
is behind it keep the shape before fog, water and a day's sky. Its light also
shines on the land and in the fog, and wisps trail behind it.

Its light tells what it does: pale blue as it stands by or circles, red from
0.8 s before a charge until the charge ends, with its lamps flaring up at the
start, and flickering blue while it has stalled. Raging, it glows white
between charges. `tune` lists `ghost`, `ghost-outline`, `ghost-solid`,
`ghost-light` and `ghost-fog`; `fx ghost` shows the wisps.

## The errand

- `quest.rs`: four parts 110 to 280 m from the body, at places that follow from
  the spot. The car takes them by driving there, any number at a time, and
  gives them back near the ghost.
- `grudge.rs`: the raider Vrana (`enemies/named.rs`) holds out at the nearest
  farm, gas station or gun shop by road that is 700 m or more from the body.
  The search waits until the ghost has said its last line, then a notice names
  the hunt and the way shows; the HUD's errand line waits likewise. The guide leads there (`Goal::Grudge`, also on its key). Vrana is there again
  whenever the player comes back, until dead; then the engine lies there.

## The blessing (`blessing.rs`)

From dusk to dawn a freed ghost gives the car 20% more energy (and recharge),
grip and armour, and no drag from soft ground. Once a night `apply_hits` lets
it take the blow that would wreck the car: a quarter of the durability is left
and nothing hurts the car for 3 s. Fireflies are scenery and never follow the
car.

## The winch (`utilities/winch.rs`)

A front utility no shop sells. Held, it hooks the ground, a prop or a raider's
car within 48 m along the line of sight and reels in. Zen owns it and shows a
sight for it.

## Sound

Each cue sits where its thing happens; what they are is in
[audio.md](audio.md#the-swamps). `swamp/music.rs` sets the `Score` by act.
Vrana's `GhostHunt` belongs to `enemies/ambush.rs`, and raiders cut into the
quiet pieces of the errand and the peace. `ghost::glide` works the
`GhostMotor`.

## Saves

Additive lines: `ghost` (how it ended), `grave`, `spared` (the night), `errand`
and `grudge`. Without them the story has not begun.

## Trying it

`tp 2085 -3145` in seed 3008233170, `hour 23`, `fireflies`. The console's
`ghost` goes on from there: `hook` fires the hooks, `free` breaks the
turrets, `parts` and `engine` put what the errand needs into the car, `bless`
frees the ghost, and `forget` starts over. Scripts read `ghost` in `mrow.state`.
