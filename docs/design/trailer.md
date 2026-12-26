# The next trailer

A plan for the trailer after the first one, which `tools/trailer/` builds in
Blender. The new one takes nothing from it: new story, shots, hero, music and
scripts.

## Pitch

A fairytale adventure out of a vehicular combat game, told without a word: no
voice, no lines on screen. One thing causes the next, and the hero acts like a
small animal that is learning to bite.

It is hunted, and hides with its lamps out. Far out at sea a light blinks
twice. It blinks back, and goes to find whoever that was. What it meets on the
way arms it; the hunters meet it again. Where the road ends in the sea it blinks
twice once more, and is answered from under the water, by lights far too large.

Two threads run through it: **the journey**, from the bare hatchback to a
formidable machine (its stages are `STAGES` in `tools/tale/hero.py`), and **the
call**, two blinks with two notes in the music.

144 BPM: a beat is 10 frames, a bar 40 (1.667 s), 40 bars are 66.7 s.

| Frames | Shot | What happens | Stage |
| --- | --- | --- | --- |
| 0–70 | hunted | In the middle of a chase: the hero towards us, raiders behind, shells landing | 0 |
| 70–110 | rammed | From the side: the truck hits it | 0 |
| 110–160 | off_road | It breaks away over the bank, into the trees | 0 |
| 160–240 | hide | Night. Lamps out, shaking; the hunters' lights go by; one lamp peeks | 0 |
| 240–320 | call | Past its shoulder, the sea. A far light blinks twice; it blinks back | 0 |
| 320–400 | ghost | The swamp: something is behind it, and closing | 0 |
| 400–420 | clamp_gun | A gun slams on its roof, the springs give | 1 |
| 420–480 | turn | The same road: it whips round and fires; the ghost bursts | 1 |
| 480–560 | knight | A tank aims at it. It dips its nose, a bow; the gun is lowered | 1 |
| 560–580 | clamp_wheels | Mud tyres | 2 |
| 580–640 | dragon | It jumps the crossing right in front of the armoured train | 2 |
| 640–720 | bird | Rain: the searchlight finds it, rockets walk after it | 2 |
| 720–740 | clamp_cannon | The cannon | 3 |
| 740–800 | standoff | The hunters again; this time it stands in the road, and blinks twice | 4 |
| 800–880 | chase | Beside the train, which burns | 4 |
| 880–930 | falling_bird | One round, and the storm comes down | 4 |
| 930–1080 | leap | Over the mound, through the truck, slow for a breath | 4 |
| 1080–1236 | sea_road | Shells, the wave, and the Spires | 4 |
| 1236–1320 | flight | It drives on among them, small | 4 |
| 1320–1390 | pier | The end of the road. It blinks twice | 4 |
| 1390–1480 | answer | The lanterns die; two huge lights open under the water | 4 |
| 1480–1600 | title | MROW, out of the dark | |

The clues hint and never answer: [characters.md](characters.md) leaves the
cause and the truth of the last war open. No people, and what is in the sea is
neither shown nor named.

## Camera and motion

- The camera is a person's: at eye height, 35 to 65 mm, on a tripod, a dolly or
  a chasing car. It does one thing per shot. It follows the car a little late
  and corrects (`Take.operator`); it never knows where the car will go.
- Cars surge, correct their steering, dive when they brake and lean out of a
  bend (`Run`). A standing car idles, and shows its mood with its lamps and its
  springs.
- Every shot starts in motion and ends on something that makes the next one
  necessary.

## How it is made

- **In Blender**, by the scripts in `tools/tale/`: ray traced with Cycles; with 12
  samples at a third of the size a frame takes under a second, less than Eevee
  needs for these sets. No
  frame is captured from the game; its models are used, its pictures only
  inspire. Rocks, water, mist and light are built for the film.
- **The hero** is the starting hatchback in teal over cream, put together from
  the game's own parts ([car-parts.md](car-parts.md)). Raiders wear amber and
  red, so it stands out from them.
- Cars move by a small simulation of tyres and springs, never by hand-set keys.
- **New music** that starts in the chase and falls silent twice: at the call,
  and before the answer. It shares nothing with the first trailer's score.

## Steps

1. Pitch and shot list: the table above and a collage of its frames.
2. Prove the look on one shot, the sea road.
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
