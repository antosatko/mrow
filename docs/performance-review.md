# Performance review

Measured on an Intel Iris Xe (i5-1335U) at 2560x1440 with the settings of a
light setup: render scale 75, view distance 5, no shadows, ambient occlusion,
antialiasing or grass. Midday, car standing still, about 4 s per place. How the
drawing works is in [design/performance.md](design/performance.md).

## Frame times

Milliseconds, without and with the depth prepass and the cheaper ground
shaders. "Solid" is the opaque pass plus the prepass on the graphics card.

| Place | Median before | Median now | Solid before | Solid now |
|---|---|---|---|---|
| road | 50.8 | 49.7 | 45.1 | 36.1 |
| forest | 133.8 | 65.5 | 88.2 | 49.5 |
| town | 69.2 | 48.0 | 64.1 | 34.0 |
| swamp | 49.9 | 48.5 | 41.7 | 33.7 |
| lighthouse | 66.5 | 47.8 | 55.2 | 31.1 |

Medians gather near multiples of 16.7 ms, as if frames waited for the display,
so a saving on the card does not always show in them. One run each: differences
of a few milliseconds are noise.

## Open: graphics card

- The opaque pass is still two thirds of a frame. A lower render scale is the
  strongest setting: 37 instead of 75 took town's pass from 56 to 30 ms.
- Anisotropic filtering at 4 instead of 16 saves about 2.6 ms and blurs the
  ground, so it stays at 16.
- The sky's light probes and atmosphere take about 4 ms every frame.

## Open: processor

Not the limit on this machine. From a `profile` build, per frame of about 79 ms:

- Interface layout 3.4 ms, plus clipping 0.8 and stacking 0.6, with no window
  open: Bevy walks the nodes of every closed window too.
- Physics 6.5 ms and `propagate_collider_transforms` 1.9 ms, over about four
  fixed steps per frame; fewer at higher frame rates.
- `prepare_ground_textures` stops the main menu once for up to 0.2 s while it
  makes mipmaps.
- `race_hud.rs` and `utility_hud.rs` look up and parse their strings each frame.

## Open: found by reading, not measured

- `terrain/height.rs`: a normal takes four full height samples, and
  `ground_kinds` samples again.
- `OnceMap` caches of the land are never emptied, so long drives grow memory.
- `terrain/towns/graph.rs` compares every pair of streets; `roads/way.rs`
  searches a plain list for the next node; `share_out` in `roads/network.rs`
  tries every way to share out doors, which is fine for the usual two.
- Console searches and the map export run on threads of their own, outside the
  task pool's limits.
- Saving happens on the main thread. Debris has no overall limit.
