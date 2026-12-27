# Performance benchmark

Part of the `tools` feature, which `cargo run` and `cargo play` have and the
build for players (`cargo dist`) does not.

`BenchmarkPlugin` (`crates/mrow-core/src/benchmark/`) records every run and
writes two files to the data folder when the game closes (on `AppExit`, or
when the app is dropped): `benchmark.txt` and `benchmark-heatmap.html`. The
previous run's files are kept as `.bak`, so two runs can be compared.

`benchmark.txt` starts with the build profile, CPU, RAM, GPU, and the window's
size and present mode; with vsync (`Fifo`) the frame rate is capped at the
display's refresh rate. Then, for each `AppState`: time spent, average and
1%-low FPS, frame-time percentiles from a 0.1 ms histogram, hitches (frames
over 33.3 ms), entity counts, and the process's CPU and memory use, sampled
once a second on a background thread through `sysinfo`. States that update
only on input (menus, see [ui.md](ui.md)) are marked, since their frame times
include idle waits.

## Per-system timing

Built with `--features profile` (Bevy's `trace`), every system run is a
tracing span. `system_timing_layer`, installed as `LogPlugin::custom_layer`,
times those spans, and the report gains a table of the 50 most expensive
systems: milliseconds per frame over the run and per state, the slowest single
call, and calls per frame. Main- and render-world systems are both included;
systems on different threads overlap, so their sum can exceed the frame time.
Schedule runners (whose time includes the systems they run) and
`prepare_windows` (which waits for the next refresh under vsync) are listed
apart and left out of the heatmap. Live entities are counted once a second.
`benchmark-heatmap.html` shows the 60 most expensive systems over time, one
column per second coloured by milliseconds per frame, with the state of each
second above. Without the feature both stay empty.

Measure in release: `cargo run --release --features profile`.

## Drawing

The graphics card is what limits an integrated one, and nearly all of its time
goes into shading solid things. `tools/mrow.py perf` lists its passes.

- The gameplay camera always has `DepthPrepass`, so hidden ground and leaves
  are not shaded, and `NormalPrepass` with it. The normals are needed: without
  them Bevy skips the prepass fragment shader of opaque materials, so what
  `ground_prepass.wesl` and cross-fading props should drop leaves its depth,
  and the ground gets holes.
- The ground and rock shaders read only the sides of a surface that show, and
  one of the two anti-tiling offsets where the other has no share.

## Memory

One minute into a scratch world at the lowest settings the game takes about
1.5 GB of main memory (`RssAnon` + `VmSwap` in `/proc/PID/status`) and
2 GB on an integrated graphics card (`drm-total-system0` in
`/proc/PID/fdinfo/*`). `tools/mrow.py call mrow.memory` breaks both down: images
and meshes by file, and the card's allocations by name.

Every prop model is loaded at the start, so textures are what counts: about
1700, 2.6 GB as plain RGBA. What keeps them small:

- `gameplay/textures/pack.rs` takes the textures of every `.glb` as it loads
  and compresses them on the task pool (`crates/mrow-texture`): BC5 for what a
  `StandardMaterial` uses as its normal map, BC7 for the rest, a quarter of the
  size. Tiled surfaces (`Unfinished::surface`) go the same way. A material
  shows once its textures are in; loading waits for all of them. Cards without
  these formats get plain textures.
- Packed textures live on the card alone (`RENDER_WORLD`): `Image::data` of a
  model's texture is empty in the main world. Code that needs the texels has
  to read them before, or keep its own copy.
- The ground's arrays and the water stay uncompressed, since their channels
  hold unrelated values, which BC7 in one mode blurs together.
- Only models named in `pack.rs` (`smooth`) get mipmaps, which add a third.
  Those of leaves keep the share of the picture they cover
  (`textures/cutout.rs`), or crowns would thin out with distance.
- `src/app/memory.rs` has glibc return large freed blocks at once. Left to
  itself it kept some 3 GB of decoded pictures after loading. The same file
  has the card's memory reserved in small blocks, and turns off wgpu's checks
  of indirect draws where DirectX is not used (400 MB).

## Screenshot tour

For pictures of a game that stays open, use `tools/mrow.py shot`
([scripting.md](../scripting.md)) instead.

Also part of `tools`: with `MROW_SHOTS` set to comma-separated `tp` targets
(for example `meadow,farmland,forest`), `ScreenshotTourPlugin`
(`gameplay/screenshots.rs`) continues the autosave, teleports to each target,
waits for the land to load and the grass to settle, saves the window as
`screenshots/<unix time>/<n>-<target>.png` in the data folder, and quits. Set
`MROW_DATA` to a scratch folder to keep the player's settings and saves
untouched, and lower the volume there for silent runs.
`park@-20:30:0:-25,.@0:3:90:0` also places the camera: metres forward of the
car and up, degrees turned left and up; `.` takes another look from the same
stop, and `!speed 90` runs that
console line instead of teleporting.

With `MROW_ORDERS` set to a file the game stays open after the tour and takes
further targets from that file whenever it appears; `quit` ends it. Together
with the console's `tune <name> <value>`, which sets a number the renderer
reads through `tuning::tune` until the game closes (`tune` alone lists them),
looks can be compared without building again. Each picture logs how long a
frame took, and the passes that took the graphics card longest: a window in
the background may be capped at 60 frames per second, which hides costs.

Every full-screen effect in `Core3d` needs a set order against every other:
each hands on the picture as it runs, so two without one lose what came before.

## Recorded drives

With `tools`, every drive that can be saved is recorded (`gameplay/replay.rs`)
to `replays/<unix time>/` in the data folder: the save it starts from, the
settings, and `track.txt`, which gets the driver's controls whenever they
change and a snapshot of the car and the camera every 200 ms. Each line is
written at once, so the recording reaches up to a crash; one that ends with
`end` did not crash. The newest ten are kept.

`MROW_REPLAY=<folder>` plays one, windowed and silent, and logs every frame
with what appeared in it. `MROW_REPLAY_TIMES=5` plays it that often in one
run. The run keeps its own files in `run/` inside the recording. Playback
repeats the route, the view and the driving, not the exact timing of loading,
nor enemies, windows and trades.
