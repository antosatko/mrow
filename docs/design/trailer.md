# The next trailer

A plan for the trailer after the first one, which `tools/trailer/` builds in
Blender. The new one takes nothing from it: new story, shots, hero, music and
scripts.

## Pitch

A fairytale adventure out of a vehicular combat game. It is told like a bedtime
story in which every figure is a vehicle, and told straight until the line "It
also had a gun". Lines on screen, no voice:

| Line | Shot |
| --- | --- |
| Once upon a time, the cars woke up. | A flower meadow at sunrise; the car's lamps come on |
| Nobody knows why. | The car alone on a farm road |
| One of them drove off to find out. | The lighthouse of the Reefs at sunset |
| It met a ghost. | The swamp at night: fireflies, the wreck, the cables |
| An old knight, half blind. His squire. | The tank and its spotter in the woods |
| A dragon. | The armoured train at a station, low sun |
| And a bird the size of a storm. | The gunship's searchlight in the rain |
| It also had a gun. | The roof gun fires, lit by the blast |
| So that was the end of manners. | The fight: raiders, then all of the above |
| And where the land ended, the road did not. | The Spires, the big reveal |
| Something out there was waiting. | The pier, searchlights over the ships |
| So it kept driving. | The sea road by night, then the title |
| The end is up to you. | Last card |

"Nobody knows why" is all it says of the lore: [characters.md](characters.md)
leaves the cause open, and there are no people.

## How it is made

- **Filmed in the real game**, raytraced (the `raytracing` feature, setting
  `cinematic`), with a scripted camera through `tools/mrow.py`. Cars then move
  as physics allows, and the Spires need no rebuilding for Blender.
- **The hero** is the starting hatchback in `paint all 3fa7a3 two-tone f0e3c0`.
  Raiders wear amber and red, so it stands out from them.
- **New music** that goes from a quiet storybook opening to the fight and back.
  It shares nothing with the first trailer's score.
- Seed 3008233170. The ghost sets its trap only if the fireflies gather while
  the car is more than 45 m away: order them, wait for `lurking`, then go in.

## Steps

1. Pitch and shot list: the table above and a collage of its frames.
2. Prove the motion on one shot: a moving camera and a driven car, recorded at
   an even frame rate.
3. Rough cut, every shot at its final length, to the music.
4. One finished frame per shot: hour, weather, effects, colour.
5. Film, mix and cut.
6. Watch it through with sound, and check the file against Steam's current
   trailer requirements.

The film and the mix stay out of git: the game's sounds may not be published
as files.

## Done when

No vehicle visibly breaks physics, the Spires have their moment, nothing is
taken from the first trailer, and nothing contradicts characters.md.
