# Performance review

## Scope and method

This is a static review of the current Rust/Bevy workspace, with particular
attention to ECS and change detection, fixed-step physics, procedural
algorithms, async tasks and OS threads, allocations, spatial queries, UI
projection, audio, persistence, and benchmarking. No existing source files
were edited.

Path shorthand: unprefixed gameplay paths are under
`crates/mrow-gameplay/src/`, `game-ui/` is under `crates/mrow-game-ui/src/`,
`core/` is under `crates/mrow-core/src/`, and `mrow-ui/` is under
`crates/mrow-ui/src/`.

The findings below are code-evidenced. No release-profile playtest, FPS
measurement, allocation profile, or runtime cache/debris measurement was
performed. “High” and “medium” describe the likely impact and how broadly the
code is exercised, not a measured benchmark result.

## Executive summary

The largest risks are:

1. **Repeated full terrain evaluation.** A normal costs four full height
   evaluations, and `ground_kinds` repeats height, normal, land, and built
   lookups. These samples are used by camera, navigation, fixed physics,
   enemies, scattering, console searches, and map generation.
2. **Exponential road assignment.** `share_out` enumerates
   `doors.len().pow(ways.len())` plans, allocates a choice vector per plan,
   and `facing` repeats it 24 times.
3. **Cache lifetime and concurrency.** Many procedural caches have no bound
   or eviction policy, while several use check-then-compute-then-insert
   rather than single-flight initialization. Long drives can therefore grow
   memory, and overlapping tasks can repeat expensive work.
4. **Unbounded or unmanaged background work.** Survey queues all jobs for a
   stage; console searches and map export use raw threads; export also uses
   all available cores. The six-task chunk cap does not cover these paths.
5. **ECS/physics scale.** The default view distance selects 489 chunks in one
   radius-12 set before the look-ahead set and retention margin. Each chunk
   has four LOD meshes and a heightfield collider, and props add independent
   bodies, colliders, mesh parts, and imposters. Distance fading does not
   remove those ECS or physics entities.

There are also good foundations to preserve: chunk generation already uses
`AsyncComputeTaskPool` with a six-task cap, `Patch` reuses grid samples,
some caches already use `Arc<OnceLock>` single-flight initialization, many UI
projections use `set_if_neq`, and menus use reactive low-power updates.

## Priority index

| ID | Priority | Area | Finding |
| --- | --- | --- | --- |
| H1 | High | Terrain sampling | Full height/normal/ground pipelines are repeated in hot paths. |
| H2 | High | Road generation | Exhaustive Cartesian road-door assignment is exponential. |
| H3 | High | Procedural caches | Caches are unbounded and several are not single-flight. |
| H4 | High | Async and OS usage | Survey, console, and export work is not bounded or managed uniformly. |
| H5 | High | ECS/physics/rendering | Default chunk and prop counts can create thousands of entities and colliders. |
| M1 | Medium | Map export | 512×512 pixels each invoke several expensive terrain queries; workers use all cores and panics are hidden. |
| M2 | Medium | Town generation | Street arrangement is quadratic and node lookup is a linear scan. |
| M3 | Medium | Road navigation | A linear-scan priority queue and copied path vectors add avoidable work. |
| M4 | Medium | Weapons | Full sorts and linear deduplication occur in projectile/effect hot paths. |
| M5 | Medium | Fixed-step car physics | Per-car allocations, repeated child scans, and invariant recomputation. |
| M6 | Medium | ECS change detection | Mutable access and unconditional writes mark unchanged data changed. |
| M7 | Medium | UI projection | Strings, markup rendering, formatting, and layout work happen every frame. |
| M8 | Medium | Debris | Breaking props can create many uncapped dynamic physics entities and material copies. |
| M9 | Medium | Persistence | Save/autosave performs synchronous cloning, serialization, and file I/O. |
| L1 | Low | Audio | Per-frame voice collection and redundant sink updates. |
| L2 | Low | Benchmark/OS | Per-frame metadata formatting, an O(n) entity count, and broad sysinfo refreshes. |
| L3 | Low | Startup | Imposter baking creates many render entities and clones readback data. |
| L4 | Low | Railing contacts | Every railing contact scans all railings for a broken flag. |
| L5 | Low | Code quality | Clippy and small iterator/allocation/maintainability smells. |

## High-priority findings

### H1 — Repeated full terrain sampling

`TerrainHeight::height` evaluates land, erosion/raw height, and built features
(`crates/mrow-gameplay/src/terrain/height.rs:386-390`). `normal` then calls
that full pipeline four times for central differences
(`height.rs:464-467`). `ground_kinds` explicitly says it samples everything
afresh and calls height, normal, land, and built again
(`crates/mrow-gameplay/src/terrain/height/cover.rs:80-86`).

This is not just noise arithmetic: `height()` asks for `built()`, which asks
for roads, towns, stations, and sites (`terrain/height/places.rs:190-200`).
A road miss can in turn index road tiles (`terrain/roads/mod.rs:235-250`).
Thus a seemingly simple height query can trigger a large procedural
subsystem.

Hot or high-amplification callers include:

- camera follow every frame (`camera.rs:324-330`);
- up to 22 navigation arrow positions, with two height samples each in the
  off-road row (`navigation.rs:338-369`);
- fixed-step gyro and propeller water queries (`utilities/physics.rs:142-166`);
- every enemy’s look-ahead samples (`enemies/drive.rs:70-85`);
- enemy spawn placement, which takes five heights for each of up to 12
  attempts (`enemies.rs:212-234,266-274`);
- scattering, where the source itself notes that a normal is four heights
  (`terrain/scatter.rs:135-165,200-215`);
- console mud and dry-spot searches (`console/search.rs:226-237,290-300`);
- map and race-map pixel generation (`terrain/export.rs:119-153`,
  `race/map.rs:85-93`).

**Recommendation:** introduce a combined sample API that computes height,
normal, land, built features, and ground weights from one shared sample set.
Use the existing `Patch` grid approach for generation and a bounded spatial
heightfield/sample cache for runtime queries. In particular, make
`ground_kinds` accept already-computed height/normal/land/built values rather
than resampling them. Avoid an unbounded global memoization cache; see H3.

### H2 — Exponential road-door assignment

`share_out` computes `count.pow(ways.len())` and enumerates every assignment
(`crates/mrow-gameplay/src/terrain/roads/network.rs:124-142`). Each plan
allocates a `Vec<usize>`, recomputes powers, and scans `choice` for every
unused door. `assigned` calls it for a site/road pair, while `facing` calls
it for 24 candidate yaws (`network.rs:146-175`).

This is primarily a loading and first-access cost, but it can be severe when
a site has several entrances and roads. The power calculation also has no
overflow guard.

**Recommendation:** replace the Cartesian enumeration with a bounded
assignment heuristic or a DP/min-cost assignment over the smaller dimension.
Memoize the ways and the result where appropriate, and explicitly handle
empty/large inputs and overflow. Add a regression test only if a boundary
case would otherwise break silently.

### H3 — Unbounded caches and duplicate async generation

The procedural maps retain entries for the lifetime of `TerrainHeight`:

- roads, routed roads, cells, bridges, ramps, rails, rests, roadsides,
  channels, climbs, scouted pairs, and links
  (`crates/mrow-gameplay/src/terrain/roads/mod.rs:217-230`);
- traced, big, joined, and indexed rivers
  (`crates/mrow-gameplay/src/terrain/rivers/mod.rs:313-322`);
- sites and turned sites (`terrain/sites.rs:182-184`);
- towns and summits (`terrain/towns/mod.rs:114-148`,
  `terrain/summits.rs:45-82`).

I found no eviction or size bound in these maps or in chunk reset
(`terrain.rs:260-269`). A new game replaces the `Terrain` resource
(`world.rs:184-191`), but an endless drive within one world keeps adding
entries. Temporary console/export queries can populate large areas too.
Town values can be particularly large because towns contain hundreds of
buildings.

Several maps also use read-check, compute, then write/`entry.or_insert`:

- road tile indexing (`roads/mod.rs:235-250,516-641`);
- road and routed-road caching (`roads/mod.rs:348-390,436-462`);
- river tracing, joining, and indexing (`rivers/mod.rs:346-440`);
- site placement (`sites.rs:238-276`).

Overlapping tasks can therefore compute the same tile, pair, region, or river
more than once and then contend on the write locks. Road tile indexing also
holds several map write locks together while inserting results
(`roads/mod.rs:602-641`).

There is already a good single-flight pattern in this codebase: `TownMap`,
`SummitMap`, `RoadMap::climb`, and `RoadMap::links` store an
`Arc<OnceLock<...>>` and initialize it with `get_or_init`
(`towns/mod.rs:137-148`, `summits.rs:67-82`, `roads/climb.rs:149-175`,
`roads/links.rs:80-93`).

**Recommendation:** use the existing per-key `OnceLock` pattern for single
values, and a per-tile/single-flight computation for multi-cell indexing.
Do not hold a map write lock during expensive computation. Add a bounded
retention policy tied to a memory budget or loaded region, with in-flight
entries protected from eviction. Since terrain is documented as a pure
function of the seed, bounded entries can be regenerated on demand without
changing world content.

### H4 — Async tasks and OS threads are not bounded uniformly

Chunk streaming has a useful six-task cap (`terrain.rs:82-85,317-354`), but
other paths do not share it:

- `Survey::begin` spawns every job for a stage onto `AsyncComputeTaskPool`
  and stores all tasks (`terrain/survey.rs:145-233`). `run_survey` polls the
  entire job vector every loading frame (`survey.rs:259-274`). The pool may
  limit active workers, but queued tasks and per-frame polling are unbounded.
- Background console searches spawn a raw OS thread and the command waits up
  to 100 ms on `recv_timeout` (`console/background.rs:48-77`). `stop` only
  signals the pace and does not join the thread (`background.rs:40-45`).
  The per-frame line clone is at `background.rs:101-110`.
- Ordinary teleport runs `find` synchronously with `Pace::free()` on the
  gameplay input path (`console.rs:448-458`). Road/ramp/rest searches have
  only one pace check before a large roads-near/path scan
  (`console.rs:489-492`), and mud/dry-spot inner loops have no pacing check
  (`console/search.rs:226-237,290-300`).
- Console map export starts another raw thread (`console.rs:417-422`), and
  the export sampler starts `available_parallelism()` scoped workers
  (`terrain/export.rs:119-153`). This can oversubscribe the machine alongside
  Bevy’s task pools.

**Recommendation:** use one bounded work queue/task-pool policy for survey,
navigation, console, and export work. Poll channels without blocking the
main thread, make every search loop cancellation-aware, and avoid raw threads
unless there is a specific blocking-I/O reason. Cap export workers and add
cancellation/join error handling. Joining or explicitly supervising workers
would make stop/reset behavior deterministic.

### H5 — Default ECS, physics, and render scale

The default view distance is 12 chunks (`graphics.rs:156-164`). The filter in
`wanted_chunks` selects 489 offsets at radius 12 (`terrain.rs:273-280`),
before the look-ahead set and the one-chunk retention margin
(`terrain.rs:291-320`). For comparison, the same formula selects 69 at radius
4 and 137 at radius 6.

Each settled chunk can have:

- a root rigid body and heightfield collider (`terrain.rs:359-410`);
- four LOD mesh children (`terrain/lod.rs:18-25`, `terrain/mesh.rs:140-144`);
- water, grass, town, wire, and prop children as applicable
  (`terrain.rs:405-445`);
- for each prop, a static root, sensor collider, one or more mesh parts, and
  an imposter (`terrain/scatter.rs:445-525`).

`DistanceFade` controls visibility, not ECS membership or Avian broad-phase
participation. Car wheels also perform spatial raycasts
(`car/physics.rs:252-254`), so collider count affects fixed-step physics as
well as rendering. The benchmark’s once-per-second
`Entities::count_spawned` call is itself an O(n) diagnostic
(`crates/mrow-core/src/benchmark/mod.rs:270-275`).

**Recommendation:** measure entity/collider counts and frame time in the
existing release benchmark before changing the look. Then consider far
imposter-only chunks, fewer loaded physics colliders at distance,
instancing/batching for repeated props, and lower default/preset view
distances where needed. Keep the existing nearest-first streaming and
six-task cap.

## Medium-priority findings

### M1 — Map export is an all-core, per-pixel procedural workload

`PIXELS` is 512 (`terrain/export.rs:26`), so each export samples 262,144
positions. Every position calls `stages`, biome weights, road, town, field,
and canal queries (`export.rs:119-145`). The sampler uses all available cores
and joins workers with `unwrap_or_default()` (`export.rs:120-152`), which
silently turns a worker panic into missing/empty output. The race minimap
also samples 320×320 positions with `river_base` (`race/map.rs:85-93`).

**Recommendation:** reuse a bounded height/feature grid, reduce redundant
queries, cap workers, and use the shared task pool with cancellation. Return
worker join errors instead of converting them to default pixels. A smaller
export preview or tiled generation would bound memory and CPU use.

### M2 — Town street arrangement is quadratic

`Graph::arrange` checks every segment pair twice
(`terrain/towns/graph.rs:112-151`). For every resulting cut, `node_near`
linearly scans all existing nodes (`graph.rs:153-166`). Towns are documented
as containing 400–900 buildings (`docs/design/towns.md:3`), so this is not a
negligible edge case.

`tools/city-demo/graph.js:20-49` already contains spatial-bin and
sweep-line-style approaches that can guide a fix.

**Recommendation:** use a spatial hash/grid for nearby nodes and an
x-sorted sweep or other broad-phase for segment intersections. Preserve the
two-pass behavior and deterministic ordering.

### M3 — Road navigation uses a linear queue and copies paths

`RoadMap::way` finds the next open node by scanning the whole `open` vector
(`terrain/roads/way.rs:55-99`). It also concatenates and clones complete path
vectors while expanding starts (`way.rs:77-93`). `join` performs nested
position searches and vector concatenation/copying (`way.rs:265-286`).

**Recommendation:** use the `BinaryHeap` pattern already present in
`roads/route.rs` and `roads/scout.rs`, and represent paths with parent links
or shared segments until the final materialization. This matters most when
the guide search runs on the task pool.

### M4 — Weapon culling and spatial queries do avoidable full work

- `cull_rounds` counts the query each frame and, above 700, collects and
  fully sorts all rounds (`weapons/flight.rs:485-502`).
- `cull_effects` does the same above 1,800 effects (`weapons/effects.rs:578-596`).
- `props_near` linearly deduplicates roots and fully sorts the result;
  `nearest_prop` sorts merely to take the first item
  (`weapons/projectile.rs:300-330`).
- Fire fuel repeats linear root deduplication (`weapons/burn.rs:91-113`).

**Recommendation:** maintain counts or cull periodically, use selection
rather than a full sort when only the excess oldest items are needed, use a
hash set for root deduplication, and compute nearest-without-sorting when the
caller only needs one result.

### M5 — Fixed-step car physics allocates and rescans

For every car and fixed step, `car/physics.rs` collects wheel entities into a
new `Vec` (`car/physics.rs:221-234`), scans children again to determine
`airborne` (`car/physics.rs:335-338`), and recomputes the four wheel mounts
inside the wheel loop (`car/physics.rs:239`; the array is built at
`car.rs:96-107`). Wheel raycasts are also per wheel per step
(`car/physics.rs:252-254`).

**Recommendation:** use fixed storage or a single child pass, hoist invariant
mount calculations out of the loop, and avoid allocating when the car has no
wheel children. Keep physics queries in `FixedUpdate` as required, but make
their data layout allocation-free.

### M6 — ECS change detection is unnecessarily invalidated

- `stream_grass` takes `&mut GrassMaps` for every chunk every frame, even
  when no field transition occurs (`terrain/grass.rs:282-323`).
- `prepare_ground_textures` calls `retain` on a `ResMut` pending list every
  update, including when it is empty (`terrain/ground.rs:220-225`).
- `mirror_pipelines` writes `PipelinesIdle` unconditionally during render
  extraction (`warmup.rs:103-107`).
- `loading_projection` formats the percentage and assigns bar width every
  frame (`game-ui/src/screens/loading.rs:170-195`).

These patterns can trigger downstream change detection and mutable query
conflicts, not just CPU work.

**Recommendation:** use immutable checks first and mutable access only for
actual transitions, return early for an empty pending list, compare before
writing `PipelinesIdle`, and gate loading projection on its view model plus
`Added` queries. Compare the width before assigning it.

### M7 — UI view models rebuild localized strings and markup every frame

`sync_race_hud_view_model` builds gate, bearing, call, place, result, clock,
and other strings every frame (`game-ui/src/race_hud.rs:65-139`).
`sync_utility_hud_view_model` rebuilds every card and several localized
strings every frame (`game-ui/src/utility_hud.rs:92-184`). The final
`set_if_neq` helps downstream projection, but does not avoid the candidate
construction.

This is amplified by `CarbonStrings::text` cloning the value and `plain`
parsing/rendering markup and cloning inline strings
(`crates/mrow-ui/src/strings.rs:226-250`). `sync_hud_view_model` does have a
good early return for unchanged inputs, but still formats all displayed
strings whenever telemetry changes (`game-ui/src/hud.rs:43-73`).

**Recommendation:** split static localized labels from dynamic values, cache
rendered static strings, gate synchronization on relevant inputs, and
quantize displayed values before formatting. Apply the existing early-return
pattern more consistently.

### M8 — Debris bursts have no global entity/physics cap

A crumbled fence/table creates 4–6 pieces, a haystack 16, potatoes 18, and
reeds 5 (`terrain/breakables.rs:123-153,165-205`). Each piece gets its own
entity, transform, dynamic rigid body, collider, velocity, and debris lifetime,
while sharing the source mesh and material handles until fading clones
materials. There is no global debris count cap in this path; the round and
effect caps do not cover these entities. During fading, each debris entity can
also receive its own cloned material (`terrain/debris.rs:213-250`).

**Recommendation:** cap total fragments/dynamic debris, share faded materials
where possible, and consider fewer or batched fragments for large bursts.
Measure physics and material-asset growth during sustained weapon use.

### M9 — Save and autosave I/O is synchronous

`GameSnapshot::save` reads the previous save to preserve its name, clones
loadout/armory/found/utilities data, serializes it, and writes through the
storage layer (`persistence.rs:110-160`). `Storage::write` performs temporary
file write, backup copy, and rename synchronously (`core/src/storage.rs:151-165`).
Autosave and save-request completion reread all slots
(`persistence.rs:175-195`, `persistence/slots.rs:70-87,116-172`).
Serialization also allocates temporary strings per entry
(`persistence.rs:253-320`).

**Recommendation:** move owned save data and file I/O off the main thread,
avoid rereading every slot after a single save, and use `fmt::Write`/preallocation
for serialization. Preserve the existing atomic backup/rename semantics and
report asynchronous errors through the current notice path.

## Lower-priority findings

### L1 — Audio work

`play_cues` collects every active voice into a `Vec` on every update before
reading cues (`audio.rs:241-261`), and scans that vector for each cue. Loop
sinks have speed and volume set every frame without comparing the previous
values (`audio/loops.rs:183-195`).

**Recommendation:** only build voice state when a cue exists, maintain counts
by sound kind, and compare/quantize sink levels before calling the mixer.

### L2 — Benchmark and OS sampling overhead

The benchmark records window metadata with `format!` every frame, creates a
sample vector, and calls the O(n) `count_spawned` diagnostic once per second
(`core/src/benchmark/mod.rs:244-275`). The dedicated sampler thread is a good
pattern, but it calls `refresh_processes` twice per sample
(`core/src/benchmark/sampler.rs:68-79`). In sysinfo 0.39, that convenience
method also requests disk usage, executable information, and tasks, although
only CPU and RAM are read.

**Recommendation:** cache window metadata, drain samples without a temporary
vector, maintain a live entity counter or sample less often, and use
`refresh_processes_specifics` with only the required process refresh kinds.

### L3 — Startup imposter baking

Imposters use 16 views (`terrain/imposters.rs:25-28`). The bake creates a root
and mesh children for every view and mode (`terrain/imposters/bake.rs:253-290`)
and clones readback data into the bake resource (`bake.rs:381-390`). This is
a startup/render-world cost rather than a steady-state gameplay cost.

**Recommendation:** consider offline/cached sheets, fewer views where the
visual result allows it, and avoiding readback clones when ownership permits.

### L4 — Railing contact scan

For a railing contact, `car/contacts.rs` scans every railing to find whether
any is broken (`car/contacts.rs:68-76`). This is avoidable with the existing
crash state or a maintained “any broken” flag/count.

### L5 — Small code-quality and Clippy findings

The library Clippy run completed with warnings, mostly complex types and
large system signatures. The all-targets run is blocked by the pre-existing
test error noted in Verification. Notable small items are:

- `terrain/roads/trunk.rs:67`: `.last()` on a double-ended iterator; use
  `.next_back()` to avoid iterating the whole range.
- `terrain/grass.rs:347`: a struct update has no effect because all fields
  are already specified.
- `persistence.rs:277-280`: an unnecessary `if let` over an iterator of
  `Option`; use flattening.
- `weapons/firing.rs:167-168`: redundant explicit dereferences.
- `game-ui/src/screens/loading.rs:204-207`: manual `BuildHasher::hash_one`.
- Dozens of `too_many_arguments`/`type_complexity` warnings, including
  `car/physics.rs:137` and `railings.rs:199`. These are maintainability
  concerns rather than proof of a runtime bottleneck; grouping related
  system inputs into clear `SystemParam`s would be more useful than silencing
  the lint alone.

No first-party `unsafe` blocks were found by a grep of `crates` and `src`;
this is not a substitute for a security audit.

## Positive patterns to preserve

- `Patch` shares land, built features, heights, and normals across a chunk
  grid instead of recomputing each layer independently
  (`terrain/patch.rs:1-5,35-104`), with `LastCell` reducing shared-map lookups.
- Chunk generation uses `AsyncComputeTaskPool`, nearest-first requests, and a
  six-task in-flight cap (`terrain.rs:82-85,317-390`).
- Several caches already use `Arc<OnceLock>` single-flight initialization;
  H3 is about applying that pattern consistently and bounding retention.
- Many UI projections use `set_if_neq` and `Added` queries. `hud.rs` has an
  explicit unchanged-input early return, and `update_mode.rs` uses reactive
  low-power menu updates (`game-ui/src/update_mode.rs:32-51`, registered at
  `game-ui/src/lib.rs:38-43`).
- The benchmark design and release-profile instructions are already
  documented in `docs/design/performance.md`; use them for the measurement
  pass rather than adding a new profiling system.

## Verification

The following checks were run during the review:

- `cargo fmt --check` — passed.
- `cargo check --workspace --message-format short` — passed.
- `cargo test --workspace -q` — passed before the latest pre-existing debug
  test edit; the two nonempty test targets each passed 3 tests.
- `cargo test --workspace --no-run` — passed on the current tree; this built
  the test executables without executing the debug map-export test.
- `cargo clippy -p mrow-gameplay --lib --message-format short` — passed with
  warnings, including the iterator and maintainability findings above.
- `cargo clippy --workspace --all-targets --message-format short` — could not
  complete: the current uncommitted `terrain/tests.rs:43` has ambiguous
  numeric types at `x.abs()` and `z.abs()` (E0689). That test edit was not
  changed by this review.

No runtime performance claim is made from these checks. The next useful step
is a release-profile run with the existing benchmark, recording entity and
collider counts during loading, sustained driving, console teleport/search,
map export, and heavy weapon/debris use.
