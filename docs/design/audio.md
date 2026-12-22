# Audio

`gameplay/audio.rs` owns sound. `Sfx` lists every sound and its files in
`assets/audio/` (`<stem>.ogg`, or `<stem>-0.ogg`, `-1`, ... for variations);
missing files are skipped, so the game runs silent without them.

## One-shots

Any system writes a `SoundCue` (an `Sfx`, an optional world point, a gain).
`play_cues` picks a random variation and a slight pitch change, and drops the
cue when that sound already has `max_voices` copies playing, so rapid fire
does not pile up. Cues with a point are spatial: the gameplay camera carries
the `SpatialListener`, and sounds play at full volume within 18 m and fall
off with the square of the distance beyond (`DefaultSpatialScale`).

Where cues come from: `weapons/firing.rs` (each shot, the scattergun's
pump, a machine gun jamming), `weapons/effects.rs` (round impacts by surface,
explosions), `terrain/debris.rs` (a prop toppling), `enemies.rs` (an enemy
wrecked), `audio/cues.rs` (blows to the car, landings after 0.35 s of air,
the car wrecked, enemy hits, pickups), and `ui/sounds.rs` (a click on every
`Activate`).

## Loops

`audio/loops.rs` runs the player's engine, tyre, wind, rain, and railgun-charge
loops and one spatial engine loop per enemy car and per train engine. Engine pitch comes from a
simulated five-speed gearbox over the share of top speed, and revs freely
in the air; volume rises with throttle. Pitch and volume ease toward their
targets, and loops pause while physics is paused.

## Volume

`PlayerSettings::volume` (0–100 %, Settings → Sound) scales everything on a
squared curve. One-shots take it when they start; loops every frame.

## Sound files

`tools/make_sounds.py` cuts and levels CC0 recordings (`assets/audio/CREDITS.md`).
Loops are built to repeat without a seam, since the game re-pitches them
while they play. The engine is four layers (idle, low, mid, high revs), each
time-warped to a steady pitch listed in `ENGINE_LAYERS`; the player's engine
plays all four, crossfaded by pitch, and enemies play the mid layer.
