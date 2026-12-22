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
`tools/make_sounds.py` prints. Off the throttle the sound is quieter and
duller. A simulated five-speed `Gearbox` turns the share of top speed into
revs, cuts the load while it changes, and lets the engine rev free in the
air. The game sets `Dials`, which the audio thread reads. A player's car
under half its durability misses beats.

`EngineLoops` gathers the loops as they load; an engine starts once its own
are ready. Engines out of earshot are paused.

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

## Volume

`PlayerSettings::volume` (0–100 %, Settings → Sound) scales everything on a
squared curve. One-shots take it when they start; loops every frame.

## Sound files

`assets/audio/*.ogg` and the recordings they are built from (`recordings/`)
are kept out of git, because their licence does not allow publishing them as
sound files: see `assets/audio/CREDITS.md`. They ship inside the packaged
game. `tools/make_sounds.py` builds them from `tools/sounds/effects.py` and
`engines.py`, and levels each by perceived loudness. To add a sound, add it
there, add an `Sfx`, and its row in `FILES`.
