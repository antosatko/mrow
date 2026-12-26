# Mrow — Architecture and UI Design

## Goals

Mrow is a small Bevy 0.20 driving game: an endless procedural landscape and a
physics car. Keep the architecture simple enough for rapid iteration while
making gameplay, presentation, and navigation independently understandable.

All game UI is authored with Bevy Scene Notation (BSN). Rust systems may update
state and project it into components, but they must not construct UI trees
imperatively.

## Source layout and module boundaries

The game is split into crates by layer, so an edit recompiles only its crate
and the crates above it. Each crate depends only on those listed above it:

| Area | Location | Responsibility |
| --- | --- | --- |
| Core | `crates/mrow-core/` | Top-level `AppState`, `Storage` (data folders), and `UiSet` ordering |
| Textures | `crates/mrow-texture/` | Compressing textures into the formats graphics cards read |
| UI library | `crates/mrow-ui/` | Reusable Carbon theme, BSN widgets, and presentation-only behaviours |
| Gameplay | `crates/mrow-gameplay/` (`gameplay/`) | Terrain, car physics, weapons and upgrades, utilities, shops, camera, world setup, persistence, controls, and `UiStack` |
| UI | `crates/mrow-game-ui/` (`ui/`) | Overlay navigation, BSN scenes, input, and presentation projection |
| Scripting | `crates/mrow-script/` | Development only: the port, events and WebAssembly host for scripting the running game |
| Application | `src/` (`app/`) | Binary: Bevy app construction and plugin composition |

Each `.rs` file starts with a `//!` comment stating what it owns. List them
all instead of keeping a module table here:

    grep -rn -m1 "^//!" src crates --include=*.rs

Docs write `gameplay/x.rs` for `crates/mrow-gameplay/src/x.rs` and `ui/x.rs`
for `crates/mrow-game-ui/src/x.rs`.

Keep the root `main.rs` limited to module declarations and starting the app.
Gameplay setup must not spawn UI. UI setup must not own gameplay-world
entities. `UiStack` lives in the gameplay crate because gameplay pauses on
overlays; it is still UI navigation state, written only by UI.

## Topic documents

This file holds the rules every change follows. Feature designs live in
`docs/design/`; open only the one the task touches.

| File | Read when changing |
| --- | --- |
| [characters.md](docs/design/characters.md) | Lore, or anything that names, voices or adds a character: the premise and the groups |
| [driving.md](docs/design/driving.md) | Car physics, controls, camera, HUD |
| [vehicles.md](docs/design/vehicles.md) | Vehicle models, stat budgets, garage, game modes and zen, durability, wreck screen |
| [car-parts.md](docs/design/car-parts.md) | The Adventure car's parts, their stats, models and mounts, paint, and the editor |
| [racing.md](docs/design/racing.md) | Race challenges, courses and gates, medals and records, rivals |
| [weapons.md](docs/design/weapons.md) | Turrets and their behaviour, the loadout, projectiles |
| [particles.md](docs/design/particles.md) | Fire, smoke, dust, spray and other particles, their lights, how they are lit and drawn |
| [gun-building.md](docs/design/gun-building.md) | Upgrade sockets and tags, stacking order, fire, pickups, the gun-building window |
| [utilities.md](docs/design/utilities.md) | Utilities and their slots, scrap, shops and repairs at places of interest, the guide along the roads |
| [deliveries.md](docs/design/deliveries.md) | Delivery jobs: offers, cargo and what harms it, ambushes, pay |
| [enemies.md](docs/design/enemies.md) | Enemy cars: spawning, AI driving, guns, and upgrades; sieges of towns |
| [hunters.md](docs/design/hunters.md) | The tank that roams the woods, its spotter, their tracks, and the helicopter |
| [environment.md](docs/design/environment.md) | Sky, sun, haze, sea, clouds, graphics settings and presets |
| [weather.md](docs/design/weather.md) | Weather schedule, rain, fog, lightning, forecast stations |
| [roads.md](docs/design/roads.md) | Road network, routing, trunks and forks, bridges, tunnels, railings, ramp trucks |
| [railways.md](docs/design/railways.md) | Railways between towns: which are joined, stations, routing, level crossings, track, trains, the fight with the armoured train |
| [fixtures.md](docs/design/fixtures.md) | Model-only props: electricity poles and wires, barriers, farm machines and clutter |
| [farmland.md](docs/design/farmland.md) | Farmland biome: fields, hills, crops, canals, tree lines, dirt tracks |
| [swamps.md](docs/design/swamps.md) | Swamp biome: where swamps are, marsh pools, their mud, how roads cross them, fireflies and their gathering |
| [swamp-ghost.md](docs/design/swamp-ghost.md) | The event at a gathering: hook turrets, the ghost, its errand and grudge, its blessing, the winch |
| [spires.md](docs/design/spires.md) | The Spires: rare straits of rock pillars crossed by a sea road, their waterfalls, mist, viaducts and roadside models |
| [masaryk.md](docs/design/masaryk.md) | The patrol ship President Masaryk: her measures, their sources, what is uncertain, and how to rebuild her |
| [reefs.md](docs/design/reefs.md) | The Reefs: a rare rocky coast with a lighthouse to light, an earth pier with a harpoon gun to man, and the fight with the wrecks offshore |
| [terrain.md](docs/design/terrain.md) | Height field, erosion, biomes, map export, places of interest, chunk streaming, ground material, grass |
| [props.md](docs/design/props.md) | Props: placing, knocking over, far imposters, their models |
| [rivers.md](docs/design/rivers.md) | Rivers and lakes: drainage, lake levels, widths, courses, valleys, the water surface |
| [vegetation.md](docs/design/vegetation.md) | Wild trees and bushes: woods and their edges, species by site, bushes, plant looks |
| [landmarks.md](docs/design/landmarks.md) | Rare landmarks: forest lodges, radio masts, hunting stands, fire lookouts |
| [towns.md](docs/design/towns.md) | Towns (old river cities and market towns): where they stand, how streets and houses are laid out, how they fit the world |
| [journal.md](docs/design/journal.md) | The photo journal of Zen: its subjects, how a photo is taken and judged, where it is kept, its window |
| [ui.md](docs/design/ui.md) | Menus, settings, keybinds, saves, toasts, windows |
| [trailer.md](docs/design/trailer.md) | Plan for the next trailer: what to keep, the steps and who approves them |
| [dev-console.md](docs/design/dev-console.md) | Command-oriented developer console shell, native scripting, safety, and script library |
| [scripting.md](docs/design/scripting.md) | How scripts reach the running game, the WebAssembly host, what mods would need (using it: [docs/scripting.md](docs/scripting.md)) |
| [audio.md](docs/design/audio.md) | Sounds: cues, loops, volume, sound files |
| [performance.md](docs/design/performance.md) | The benchmark report written on exit, memory and how textures are packed, the screenshot tour |

## System ordering

`Update` runs `UiSet::Input` → `GameplaySet::Input` → `GameplaySet::Simulation`
→ `UiSet::Projection`. Driving physics runs in `FixedUpdate` from the
`CarControls` resource; Avian steps in `FixedPostUpdate`. The camera follows
the interpolated car transform in `PostUpdate` before transform propagation.
Physics time is paused whenever an overlay is open or the game is not in play.

## Per-frame cost conventions

Systems that run every frame must not mark unchanged data as changed:

- Write `Visibility`, colours, transforms, and resources with `set_if_neq`
  (or compare first). Write `Node` fields and `Text` only when they differ.
- Gate projection systems on change: skip work unless their model resource
  changed or new target entities were added (`Added<Marker>`).
- Heavy generation (terrain chunks) runs on the async task pool and is
  attached on the main thread when done, with a cap on tasks in flight.

## MVVM in an ECS

- Model: gameplay resources and components (`CarTelemetry`, `PlayerSettings`,
  `Keybinds`, `SaveSlots`, `UiStack`).
- ViewModel: presentation-ready state derived from the model
  (`HudViewModel`, `KeybindsViewModel`, `SaveSlotsViewModel`).
- View: BSN scene functions under `ui/screens/`.

UI requests gameplay actions through request resources (`SaveRequest`,
`ExitRequest`); gameplay systems carry them out. Observers mutate state or
enqueue requests; projection systems own synchronization into UI components.

## BSN conventions

- Define every UI entity hierarchy with `bsn!` or `bsn_list!`.
- Prefix scene inclusions with `@` and separate siblings with `--`.
- Keep event observers next to the control they act on using `on(...)`.
- Systems do not spawn, despawn, or rebuild UI trees as a substitute for
  state projection.

## Adding a feature

1. Identify the authoritative model/resource for the new fact.
2. Add a request or state transition for user intent.
3. Add a ViewModel projection only when presentation needs derived values.
4. Add a BSN scene function for the visual structure.
5. If it is an overlay, add a `UiLayer` and derive visibility from `UiStack`.
6. Run `cargo fmt --check`, `cargo check`, and `cargo test`.
