# Car parts and paint

In Adventure the car is not a fixed model: it is put together from parts on
the hatchback's chassis, and its stats come from them alone. Zen and
raiders keep the whole models of [vehicles.md](vehicles.md); races bring cars
made of the same parts (`gameplay/race/designs.rs`).

## Model (`gameplay/parts.rs`, `gameplay/parts/`)

`VehicleBuild::custom` holds a `CustomCar`: one part per `PartSlot` and a
`Paint` per slot. It is the only truth about them; stat levels, mass, lamps and
mounts are worked out from it. `parts/catalogue.rs` lists every part with its
key, what it does to each stat from the hatchback's `BASE` levels, its mass,
and what the rest of the car must know of its shape (`Shape`). Stock parts
change nothing, so an all-stock car drives as the plain hatchback does.

To add a part: model it (below), add its entry to the catalogue and its name
and description to the strings (`part.<slot>.<key>`).

Every part is unlocked for now. `CustomCar::unlocked` is the one place to ask;
shops or finds can narrow it later.

## On the car

`CarLook` (`gameplay/car/look.rs`) says what a car, driven or in the preview,
wears. Its systems spawn the parts' meshes, put paint on them and swap only
what changed. Without the stock parts' files the whole hatchback stands in.
`car/paint.wesl` mixes the two colours by a pattern laid out in car space and
applies the finish; bare metal keeps its own colour.

`RefitRequest` changes the car being driven, also while the drive is paused
(`car/refit.rs`): build, tuning, mass, and durability and energy at the same
share as before. The console's `part <slot> <part>` and `paint <slot or all>
<colour> ...` send it, and work in Zen as well.

## The editor

`ui/car_editor.rs` edits the garage's car before a drive (`GameSetup`) and the
one driven after (`RefitRequest`), so its page in the garage and in the
vehicle designer is the same scene (`screens/car_editor.rs`). Parts are cards
by slot; pointing at one compares its stats with what is fitted. Paint goes on
the whole car or one slot. Rims are left out of the whole car's paint and take
no pattern.

## Files

A part is `assets/parts/<slot>-<key>.glb`, and its picture in the editor
`assets/parts/icons/<slot>-<key>.png`. Both are built by
`tools/blender_parts.py`. Parts whose catalogue entry has no model (bare
places, and what sits inside the car) have neither.

- Mesh 0, `paint`: every surface the player's paint covers. Mesh 1, `trim`:
  all else (glass, rubber, lamps, bare metal). A part with nothing to paint, or
  with nothing else, still has both, the empty one a single tiny triangle
  hidden inside the part.
- Material 0, `baked`: colour, occlusion-roughness-metal and normal, shared by
  both meshes. Painted surfaces are baked in a neutral light grey of sRGB 0.8;
  the game multiplies the paint in. Their metal channel is 0 where there is
  paint and 1 where it has chipped off to bare metal, which the game leaves
  alone.
- Body parts are drawn in car space at the car's origin, with no transform of
  their own, so that patterns run on from one part to the next.
- Rims and tyres are wheels of radius 1 with the hub facing +X, as in the
  vehicle files. Wings are drawn round their mount.

## Shape: what every part keeps to

Blender coordinates: metres, +Y forward, +Z up, the origin at the middle of
the collider, 0.85 × 1.9 × 0.35 in half size. The game sees +Y as -Z and +Z as
+Y. Wheels (radius 0.31, tyre 0.2 wide) stand at x ±0.73, y ±1.16 and z -0.5
at rest, rising to -0.42 under load and up to -0.2 on hard landings; the front
ones steer by about 30 degrees.

The lower body is cut in three by two planes, `y = 0.77` and `y = -0.46`. There
every nose, body side and tail has the same outline, the stock hatchback's: half
width 0.815, top 0.17, sill -0.62, crease -0.06 with `Shell`'s own crown, tuck
and shoulder. Between the planes a part may take any shape inside its envelope.
Any nose, sides, tail and cabin fit together without a hole to look through.

| Slot | Takes up | Keeps to |
| --- | --- | --- |
| `nose` | y 0.77 to 1.8: bonnet, front wings, grille, headlamps | Cowl (y 0.77 to 1.0) top at z 0.17 to 0.2, for the cabin to stand on. Highest point 0.3. Free of anything over a disc of radius 0.28 round the hood mount, which is flat |
| `sides` | y -0.46 to 0.77: doors, sills, floor | Within x ±0.85 |
| `tail` | y -1.85 to -0.46: rear quarters, tail panel, tail lamps | Top at z 0.13 to 0.19 where the cabin stands; closed on top. Tail face at y -1.85, flat between x ±0.45 and z -0.2 to 0.12, where utilities hang |
| `cabin` | above z 0.14, y -1.85 to 1.0: windscreen, windows, roof, boot lid or bed | Skirt sunk 2 cm into the body below. Foot within x ±0.79. A flat, level spot of radius 0.36 round the gun mount at (0, -0.2), nothing within 1.3 m of it more than 5 cm higher |
| `front-bumper`, `rear-bumper` | below the lamps, from z -0.2 down | Its back closed against the body at y 1.72 and -1.76. Out to y 2.05 and -1.98 at most. Clear of steered wheels |
| `arches` | lips round the wheel arches, both ends | x 0.76 to 0.92, not above z 0 |
| `skirts` | under the doors, y ±0.75 | Below z -0.42, within x ±0.92 |
| `armour` | plates on the body sides, y ±0.7 | x 0.84 to 0.93, z -0.45 to 0.1; leave the door handles and glass free |
| `wing` | round its mount on the cabin's rear edge | Within x ±0.75, from 0.45 behind to 0.1 before the mount, no higher than 0.16 |
| `engine` | the exhaust: pipes under the tail or before the rear wheels | Below z -0.5, out to y -1.95 |
| `rims` | bead radius 0.62 | Wheel widths of the hatchback, 0.2 at radius 0.31 |
| `tyres` | radius 1, bead radius 0.62 | The same width; up to 0.75 (0.23 m) for wide ones |

Wheel arches are cut in noses and tails with radius 0.375 round (y ±1.16,
z -0.47), from x 0.5 outwards. The hood mount is at (0, 1.4), the tail mount
at (0, -1.9, 0).
