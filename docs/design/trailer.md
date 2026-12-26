# The next trailer

A plan for the trailer after the first one, which `tools/trailer/` builds in
Blender. The new one takes nothing from it: new story, shots, hero, music and
scripts.

## Pitch

A fairytale adventure out of a vehicular combat game, told like a bedtime story
in which every figure is a vehicle. Two threads run through it:

- **The journey.** The hero sets out as the bare starting hatchback, unarmed.
  Every meeting leaves something on it, and by the Spires it is a formidable
  machine. Nothing it has gained is lost again between shots.
- **The truth.** Every meeting also leaves a clue, seen for a moment and never
  explained: something older and larger is behind it all.

Lines on screen, no voice. The stage is the hero's in `STAGES` of
`tools/tale/stage.py`.

| Line | Shot | Stage | Clue |
| --- | --- | --- | --- |
| Once upon a time, the cars woke up. | A meadow at sunrise; its lamps come on | 0, bare | Every other car round it is a wreck |
| Nobody knows why. | Alone and small on a farm road | 0 | A rune stone in the corn, passed by |
| One of them drove off to find out. | The lighthouse of the Reefs at sunset | 0 | The beam rests on wrecks out at sea |
| It met a ghost. | The swamp at night. It can only flee | 0 | Fireflies gather round something sunken |
| So it found a gun. | First shot, lit by its own flash | 1, machine gun and bull bar | |
| It met an old knight, half blind. His squire. | The tank and its spotter in the woods | 2, mud tyres and sliders | The knight knows the mark on a stone |
| A dragon. | The armoured train at a station, low sun | 3, cannon and plates | The station clock has stopped, and wires run from it |
| And a bird the size of a storm. | The gunship's searchlight in the rain | 3 | Its light passes the same mark, on a cliff |
| That was the end of manners. | It stops fleeing: all of the above, fought | 4, full armour and rocket | |
| And where the land ended, the road did not. | The Spires: the sea road, shells, the reveal | 4 | The same carvings, now on everything |
| Something out there was waiting. | The pier, searchlights over the ships | 4 | All the clues in quick cuts; the water moves |
| The end is up to you. | Title, last card | | |

The clues hint and never answer: [characters.md](characters.md) leaves the
cause and the truth of the last war open. No people, and the sea serpent is
neither shown nor named.

## How it is made

- **In Blender**, ray traced with Cycles, by the scripts in `tools/tale/`. No
  frame is captured from the game; its models are used, its pictures only
  inspire. Rocks, water, mist and light are built for the film.
- **The hero** is the starting hatchback in teal over cream, put together from
  the game's own parts ([car-parts.md](car-parts.md)). Raiders wear amber and
  red, so it stands out from them.
- Cars move by a small simulation of tyres and springs, never by hand-set keys.
- **New music** that goes from a quiet storybook opening to the fight and back.
  It shares nothing with the first trailer's score.

## Steps

1. Pitch and shot list: the table above and a collage of its frames.
2. Prove the look and the motion on one shot, the sea road.
3. Rough cut, every shot at its final length, to the music.
4. One finished frame per shot: hour, weather, effects, colour.
5. Render, mix and cut.
6. Watch it through with sound, and check the file against Steam's current
   trailer requirements.

The film and the mix stay out of git: the game's sounds may not be published
as files.

## Done when

No vehicle visibly breaks physics, the Spires have their moment, nothing is
taken from the first trailer, and nothing contradicts characters.md.
