# Audio

The sound is heavy but clear: weight in the low end, a crisp edge (5 to 10 %
of the energy above 2 kHz, `crisp` in `tools/sounds/kit.py`),
and nothing that whistles. It is all built from recordings of real cars,
guns, impacts and places. `gameplay/audio.rs` owns it. The files are listed
with their behaviour in `audio/bank.rs` (`Sfx`). Missing files are skipped,
so a fresh clone, which has none, runs silent.

## Engines (`audio/engine.rs`, `audio/engine/voice.rs`)

An engine is a row of loops, each holding one engine speed. `Voice` bends the
two nearest the wanted speed to its pitch and blends them; the truck also has
separate loops for pulling and coasting. A `Character` lists an engine's
loops with the speeds they hold (cylinders fired per second), which
`tools/make_sounds.py` prints. Off the throttle the sound is a little
quieter and duller. A simulated five-speed `Gearbox` turns the share of top speed into
revs, eases the load while it changes, and lets the engine rev free in the
air. The game sets `Dials`, which the audio thread reads. A player's car
under half its durability misses beats.

`EngineLoops` gathers the loops as they load; an engine starts once its own
are ready. Engines out of earshot are paused. The player's
own is heard above tyres, wind and rain even when coasting, and bangs push
it down less than the rest (`Mix::engine`).

## Playback (`audio/clip.rs`)

Files load as `Clip`s, plain samples, and everything plays through sources of
our own at 48 kHz. Never play an `AudioSource`, or change a sink's speed or
volume while it sounds: rodio restarts its resampler at every small block of
a file, which is heard as faint tearing, and changes volume in steps. Pitch
and volume go through `Knobs` (or an engine's `Dials`), which the audio
thread follows smoothly. Endless sounds play `ONCE`, since rodio's looping
would keep a copy of every sample.

## One-shots

Any system writes a `SoundCue` (an `Sfx`, an optional world point, a gain).
`play_cues` picks a variation and a slight pitch change (none for tuned
sounds) and drops cues past the sound's `max_voices`. A cue with a point is
spatial: full volume within the sound's `reach`, then falling off with the
square of the distance. Past 40 m it arrives late, at the speed of sound, and
past 110 m guns and explosions play a duller far-off version. Loud bangs
(`Sfx::ducks`) push the loops down for a moment.

`audio/cues.rs` turns the car's blows, landings, bumps and splashes, hits on
enemies, and notices into cues; other systems write theirs where things
happen.

## Loops

`audio/loops.rs` mixes tyre rolling by the ground's `Footing` under each
wheel, slides (a squeal on tarmac, spray and stones elsewhere), wind, rain,
the railgun's charge, and gadgets. `audio/ambience.rs` plays the land around
the camera by biome, height, water and weather, and fades it with speed.
Loops pause with physics, and while silent.

## Tunnels (`audio/tunnel.rs`, `audio/tunnel/echo.rs`)

`Inside` says how far the camera is in a road or railway tunnel (`Bore`), 0
to 1. There, every one-shot of the world (`Sfx::echoes`) is also sent to one
shared `Echo`, which rings for about two seconds and dies away after leaving.
Engines ring in an `Echo` of their own. Tyres and gadgets grow louder, and
rain, wind and the land's own sounds fade.

Between the walls of the Spires sounds ring too, at half strength, but
nothing is shut out (`Inside::ring` beside `Inside::tunnel`).

## The Spires (`audio/spires.rs`)

`Surroundings` says how closely rock stands about the camera, from the sea
road's course, and how near the pier is. In the open, surf and seabirds lead;
between walls they give way to dripping and to wind that sings in the arches.
These beds are in stereo and stay up at speed. Every waterfall
(`spires::Waterfall`) has its own roar, and waves break on the rocks nearby.

Each ship has water and creaking frames at its side and a slow diesel, which
idles when moored and carries far over the water when the ship lies off the
pier with steam up (`audio/engine/ships.rs`). A big ship lying off
the pier sounds its horn now and then (`audio/ships.rs`).

`audio/spires/below.rs` hints at what is to come: every minute or two a far
call, a groan of the deep, or, when the car lingers, a heavy swell. The birds
fall silent a few seconds before. Nothing hints while a fight plays, and no
string says what it was.

## The swamps

By night a bed of mist, still water and a far bittern (`SwampNight`) joins
the frogs, and a stereo shimmer (`FireflyShimmer`) grows from 80 m to 10 m
from a gathering of fireflies, as far as it has drawn together
(`audio/ambience.rs`). `MushroomGlow` and `CableStrain` are loops for a
`Drone`; the strain's speed and level follow the pull.

The ghost car speaks with its horn: `GhostPlea`, `GhostAsk`, `GhostMourn` and
`GhostHum`, or `GhostAnger`. The plea is the first three notes of its theme.
A `GhostMotor` on its entity gives it an engine (`audio/engine/ghost.rs`): the
event's code sets the speed, throttle and wear, and stops it for a stall.
`GhostStart` cranks for 1.8 s before the engine catches, which is when
`running` should come back.

## The score (`audio/score.rs`)

Six loops in one key and time, and whole pieces that play alone, by one
source so that they cannot drift apart. `Score` holds the `Movement`, which sets their levels:

| Movement | For | Plays |
| --- | --- | --- |
| `Calm` | exploring | a dark bed, only in the Spires |
| `Watch` | ships in sight | a heartbeat |
| `Fleet` | the fight with the ships | drums and driving strings |
| `Deep` | what comes after them | huge blows, a horn, a climbing choir |
| `Wrecks` | the wrecks off the lighthouse | a lament for strings and brass that has to fight once more |
| `WrecksFar` | the same while they have lost the player or mourn | the lament from far off, going on where it was |
| `Rest` | the wrecks on their way home | the lament in a major key |
| `Ambush` | raiders after the player | low strings and drums, with a horn call in the middle |
| `Tank` | a tank after the player | the ambush in a foundry: steam hammer, cogs, anvil and pumping low brass |
| `Heli` | a helicopter after the player | the ambush at a gallop, with circling strings and trumpets |
| `Ghost` | the swamps' ghost car as it speaks | its theme: a limping waltz for mouth organ and a violin |
| `GhostFar` | its lost parts being looked for | the same, quieter, going on where it was |
| `GhostFight` | the fight with it | the theme at a run, on horns and strings |
| `GhostBroken` | the fight once its wreck is robbed | the same, running down like a gramophone and cranked up again |
| `GhostHunt` | the raider who has its engine | the theme as a chase, with a strummed lute |
| `GhostPeace` | the ghost set free | the theme in D major |
| `Legion` | the armoured train | a makeshift band of legionaries with what they have at hand |

Layers enter on the next bar and fade out over two seconds; `Deep` and the whole
pieces strike up from their start the moment they are set, so set it with the bite. Whoever runs a fight sets
`Score` and returns it to `Calm`; every drive starts calm. Ready for the
fight: `Sfx::ShipHorn`, `Breach`, `Bite`, `Roar`, `Growl` and `Lunge`. The
water of a `Breach` goes up 1.1 s in, after a rumble.

The console's `hear` plays any sound by its file name (`hear roar`) or a
movement (`hear fleet`).

## Volume

`PlayerSettings::volume` (0–100 %, Settings → Audio) scales everything on a
squared curve. Under it the world, the music (`Score`) and the interface with
its rewards (`Sfx::interface`) each have a volume of their own. One-shots take
theirs when they start; loops every frame. `Sfx::ScoreWon` closes a won fight.

## Sound files

`assets/audio/*.ogg` and the recordings they are built from (`recordings/`)
are kept out of git, because their licence does not allow publishing them as
sound files: see `assets/audio/CREDITS.md`. They ship inside the packaged
game. `tools/make_sounds.py` builds them from `tools/sounds/effects.py`,
`engines.py`, `spires.py` and `score.py`, and levels each by perceived loudness. The sounds and music
of the fights, the ambush, the tank and the helicopter come from `tools/fight_sounds.py` and `tools/fight_music.py`,
those of the swamps from `tools/swamp_sounds.py` and `tools/swamp_music.py`, which need the finished sounds of the others.
To add a sound, add it there, add an `Sfx`, and its row in `FILES`.
