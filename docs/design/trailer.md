# The next trailer

A plan for the trailer after the first one, which `tools/trailer/` builds in
Blender. **On hold until the lore is settled.** Steps marked *approval* wait
for the project owner's yes; nothing later starts before it.

## What to keep and what to change

- Keep the music: dark synthwave on sampled instruments (`score.py`,
  `studio.py`, `samples.py`).
- Keep the look of the game: its own models, textures and colours. Take it
  from the game and `docs/design/`, not from the website, which is no style
  reference.
- Vehicles must move as physics allows. The first trailer's cars follow
  hand-made paths (`cars.py`), and it shows in almost every shot.
- Show the Spires ([spires.md](spires.md)). They were missing.

## Steps

1. **Settle the lore** (*owner*). [characters.md](characters.md) leaves open
   what awakened the vehicles, the truth of the last war, and who the
   battleships among the Spires are. Decide at least how much of each a
   trailer may hint at, and write it there first.
2. **Agree the pitch** (*approval*). One sentence on what the viewer should
   feel, the three to five moments that must be in it, and any trailers to
   learn from.
3. **Write the shot list** (*approval*). For each shot: place, vehicles, what
   happens, camera, length and any words on screen. Suggested spine: the open
   road, the first threat, the fight, the Spires as the big reveal, one strange
   quiet moment, the title. Check every line and character against
   characters.md: there are no people, so no drivers or crews.
4. **Prove the motion on one shot.** Drive a stunt in the real game with a
   script ([scripting.md](../scripting.md)), record the car at every physics
   step, and play that back on the model in Blender. Scripts can drive the car
   today but read only its heading, so recording needs its full rotation and
   its wheels added to the script API. If this fails, simulate the stunt with
   rigid bodies in Blender.
5. **Make a rough cut** (*approval*). Every shot in plain grey or low quality,
   at its final length, to the music. Judge motion, camera and pace here,
   while changes are cheap.
6. **Finish one frame per shot** (*approval*). Light, weather, effects and
   colour. The Spires need building for Blender: rocks, falls, mist, sea road
   and ships.
7. **Render, mix and cut.** `make.py` does all of it and keeps what is already
   made. The first trailer took about five hours on integrated graphics, so
   render overnight or on a faster PC. The score runs at 100 beats per minute
   with hits placed on the first trailer's cuts: put new cuts on its bars, or
   move the hits in `score.py`.
8. **Check and release** (*approval*). Watch it through with sound, then check
   the file against Steam's current trailer requirements.

## Before reusing the first trailer

- Its shots use the models of their time. Render again whatever has changed
  since, such as the tank, now a T-17 with a spotter
  ([hunters.md](hunters.md)).
- Put footage of real play beside it on the store page. A Blender trailer
  must say that it is not gameplay.
- The film and the mix stay out of git: the game's sounds may not be published
  as files.

## Done when

The owner has approved steps 2, 3, 5, 6 and 8, no vehicle visibly breaks
physics, the Spires have their moment, and nothing contradicts characters.md.
