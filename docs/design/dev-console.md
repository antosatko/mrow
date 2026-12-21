# Developer console scripting shell

Status: design only. This document specifies the shell; it does not implement it.

## Purpose and scope

The current console is a useful single-line command window, but its parser and
60-character field cannot support reusable scripts. The target is one developer
window with two modes:

- **Command mode** keeps the existing commands, including `tp`, `god`, `map`,
  and the `&` background-search prefix.
- **Script mode** provides a multiline editor and a persistent scripting
  session for loops, functions, variables, and repeated world inspection or
  manipulation.

The shell is a developer tool, not an operating-system shell. It does not expose
arbitrary ECS access, process execution, networking, or unrestricted file
access. It is not available in player builds.

## Decisions

| Decision | Specification |
| --- | --- |
| Language | Rhai, embedded as a pure-Rust scripting engine. Use a raw engine with no default packages; register only the safe standard modules and game API used here. |
| Availability | A `dev-console` feature, enabled by the existing `tools` feature and excluded from player builds. The scripting dependency is optional and workspace-declared. |
| Execution | Scripts run on the game main thread in bounded submissions. They never receive `World`, `Commands`, a `Query`, or a physics context. |
| Compatibility | Command mode retains the existing grammar. Script mode is explicit, so a line is never silently interpreted as both a command and a program. |
| UI | The existing Carbon/`UiLayer::Console` window remains the only console UI. The Command/Script selector is input state within that layer, not another `UiLayer`. All hierarchy is authored with BSN. |
| Background work | The existing `&tp` search and map export remain background jobs. General-purpose background scripts are outside this shell's first version. |

Rhai is chosen because it is pure Rust and can be configured without the default
OS-oriented packages. If a different engine is selected later, the runtime
adapter and API boundary should remain unchanged.

## Request and data flow

```text
BSN Command mode or Script editor
        |
        v
ConsoleRequest { Command(text) | Script(text) }
        |
        v
Gameplay console runtime
        |---- legacy parser -> shared gameplay operations -> ConsoleLog
        |
        +---- compile/validate -> bounded script execution
                                      |
                                      v
                              ScriptApi -> typed gameplay requests
                                      |
                                      v
                                ConsoleLog
                                      |
                                      v
                         ConsoleViewModel -> BSN output
```

`ConsoleRequest` becomes a mode-tagged request rather than an untyped string.
Legacy outcomes remain structured `ConsoleOutcome` values for localization.
Script output is a separate structured entry containing developer-facing text,
severity, and source location. The UI does not execute scripts or mutate gameplay.

The current command bodies must eventually be thin wrappers around the same
internal gameplay operations used by `ScriptApi`; two independent mutation paths
must not drift apart.

## Crate and module boundaries

| Area | Responsibility |
| --- | --- |
| `mrow-core` | Console-owned storage paths only (history and the script library). No scripting engine or gameplay dependency. |
| `gameplay/console.rs` | Plugin wiring, mode-tagged requests, structured log entries, and session lifecycle. |
| `gameplay/console/runtime.rs` | Engine ownership, persistent script scope, compilation, limits, cancellation, and error conversion. |
| `gameplay/console/api.rs` | The explicit script-facing API and its validated DTOs. |
| `gameplay/console/command.rs` | Existing legacy parser, retained for Command mode. |
| `gameplay/console/background.rs`, `search.rs`, `pace.rs` | Existing bounded background search behavior. |
| `mrow-ui` | Optional reusable multiline editor and completion widgets, authored with BSN and independent of gameplay. |
| `game-ui/console.rs` | Input state, per-mode history, completion state, and ViewModel projection; split further if it approaches the file-size limit. |
| `game-ui/screens/console.rs` | The BSN window, mode controls, editor, output, and toolbar. |
| `src/app` | Feature-gated plugin composition only. |

The gameplay crate owns execution and gameplay models. The UI crate owns input,
navigation, and presentation. Neither crate constructs the other's entities.

## Window and interaction

Use the existing `game_window` owner with `UiLayer::Console`, preferably a large
window so the editor and output remain usable together. The layout is:

1. A mode selector: **Command** and **Script**.
2. A scrollable output log with severity and source information.
3. A multiline script editor in Script mode, or the existing single-line field
   in Command mode.
4. A toolbar with **Run**, **Stop**, **Reset session**, **Clear**, and script
   library **Load**/**Save** controls in Script mode.
5. A status line for the current mode, runtime state, and limits.

All controls are inside the Carbon window and have appropriate `TabIndex` and
`FocusIndicator` behavior. The editor must not trap Tab: Tab and Shift+Tab move
between controls; indentation can use separate editor shortcuts.

Keyboard behavior:

- The existing rebindable Console action toggles the window. Escape retains its
  fixed close behavior.
- Command mode: Enter submits; Up/Down recall history, as today.
- Script mode: Enter inserts a newline; Ctrl+Enter submits the whole editor.
  Up/Down move within the editor; history is available through a dedicated
  history control rather than stealing cursor navigation. These editor keys are
  handled only while the editor is focused, not as global gameplay actions.
- Tab completion offers API names and known enum keys without spawning UI
  imperatively. Completion is a presentation aid, never an execution path.
- Output follows the newest entry only while the reader is already at the end;
  otherwise the reader's scroll position is preserved.

Window chrome and help text go in `assets/strings/en.json`. Script output and
syntax errors are developer diagnostics and are shown verbatim, not translated.

## Script runtime and session

- Each submission is compiled before execution. Syntax and runtime errors include
  the script line/column where the engine provides it.
- A script scope persists across submissions in Script mode, so functions and
  variables can be defined once and reused. Command mode remains stateless.
- **Reset session** discards the scope and cancels script-owned work. Loading a
  new world or leaving a drive also resets it. Saved scripts contain source text
  only; arbitrary runtime scope is never serialized into a save game.
- Execution is cooperative and bounded on the main thread. A progress hook checks
  cancellation and operation use. Stop takes effect at the next check; a script
  cannot block the render loop indefinitely.
- Proposed defaults are 100,000 source characters, 1,000,000 operations, 16 MiB
  script memory, and 25 ms of execution per submission. These are tunable tool
  limits, not gameplay rules.
- Output is capped (for example 500 entries and 200 KB per session), and history
  is capped (for example 100 entries per mode). Excess output is discarded with a
  visible notice rather than growing without bound.
- Script failures are reported in the log and do not panic the game. A fatal
  runtime error resets the scope before the next submission.

There is no general script timer or worker-thread API in this version. A script
that needs simulation should close the console and use the normal gameplay loop;
the existing explicit background commands remain available in Command mode.

## Script API

The API is a set of narrow functions and read-only DTOs, not raw Bevy types.
Numbers are finite and range-checked at the boundary. Entity handles are opaque
IDs accompanied by kind information; they are not general component access.

| Namespace | Functions / values | Purpose |
| --- | --- | --- |
| `console` | `print(...)`, `clear()`, `help(topic?)` | Output, log clearing, and API help. |
| `car` | `position()`, `durability()`, `set_position(x, z)`, `set_speed(kmh)`, `repair()`, `set_god(enabled)` | Inspect and adjust the player car through existing gameplay operations. |
| `world` | `seed()`, `state()`, `new_seed(seed)`, `set_time_scale(scale)` | Inspect the drive and request existing world/time transitions. |
| `terrain` | `height(x, z)`, `biome(x, z)`, `find(target)`, `export_map(span)` | Read terrain and request the existing search/export operations. |
| `weather` | `get()`, `set(kind_or_auto)` | Inspect or force the existing weather state. |
| `enemies` | `set_enabled(enabled)`, `spawn(count)`, `kill_all()` | Existing enemy orders. |
| `inventory` | `give_upgrade(key, count)`, `give_utility(key)`, `add_scrap(amount)` | Existing stash, utility, and scrap operations. |
| `entities` | `list(kind)` | Read-only snapshots such as ID, kind, and position; no raw component or entity mutation. |

Positions are maps with numeric `x`, `y`, and `z` fields; XZ-only parameters use
`x` and `z`. `car.durability()` returns `{current, max}`, enum-like arguments and
results are stable strings, and entity snapshots contain `{id, kind, position}`.
API failures throw a descriptive script error rather than returning a panic or a
partial mutation.

Examples of the intended style:

```text
print(car.position())
car.set_position(2054, -3080)
car.set_speed(120)
world.set_time_scale(0.5)
weather.set("storm")
```

A script can use ordinary language control flow around those calls. It cannot
call `std::fs`, spawn processes, open sockets, read environment variables, load
arbitrary modules, or add/remove arbitrary components.

## Legacy commands and gameplay policy

Command mode preserves the current parser and user-facing wording. In particular,
`&tp <target>` retains its pace-limited background search and Stop behavior.
Script mode does not inherit the `&` prefix.

Both modes share a central policy check before a mutation is accepted:

- Cheat-like operations follow the existing race restriction (`NotInRace`).
- Enemy operations report `NoEnemies` when the current mode has no enemies.
- `new_seed` follows the existing `ChosenSeed` and Loading transition.
- Map export and teleport search use the existing job and loading-hold machinery.
- Physics remains paused while any overlay is open. Scripts do not read input in
  `FixedUpdate`; gameplay requests are carried out in the normal Update flow.

Read-only inspection is allowed where the current mode permits it. Every mutating
API function performs the same validation as its legacy counterpart.

## Persistence and lifecycle

- Command and script histories are separate and persisted through `Storage`
  using atomic writes; they are not executed automatically.
- The script library lives in a console-owned folder under `Storage`. Names are
  simple validated identifiers, never absolute paths or `..` paths. Load and save
  use the same size limits and atomic-write behavior as other game data.
- Library scripts are never auto-loaded or auto-run from save data. This keeps
  saves from becoming a script execution channel.
- On Loading or leaving a drive: cancel active work, clear the script scope and
  transient log state, and preserve only the explicitly persistent history and
  library. Existing cheat resets remain unchanged.
- The in-memory console log is not part of the game save format. A developer log
  file may be added separately, but is not required for the shell.

## Safety and build constraints

- Player builds contain neither the scripting engine nor the console window and
  do not handle the Console action. The saved keybind ID remains stable if a
  development build later re-enables it.
- The raw scripting engine has no default `os`, `io`, `package`, `debug`, FFI,
  network, process, or environment packages. Only explicitly registered safe
  modules are available.
- No script receives `World`, `Commands`, `Query`, `AssetServer`, a general
  `Storage`, or unrestricted paths. API wrappers expose only the operations above.
- Source, memory, operation, time, output, history, and library sizes are bounded.
  Stop and world transitions cancel work at cooperative checkpoints.
- Scripts are trusted developer input, not a security boundary for untrusted
  content. Do not execute scripts embedded in saves or downloaded content.

## Design sequence and verification

A future implementation should proceed in separate, reviewable pieces:

1. Feature-gated module/request/log boundaries and shared gameplay operations.
2. Bounded runtime, persistent scope, and the validated API.
3. BSN Command/Script modes, editor, toolbar, history, and projection.
4. History/library persistence, help strings, and documentation.
5. Checks and in-game validation.

Verification for the implementation must include `cargo fmt --check`,
`cargo check`, and `cargo test`, plus a player-build feature check. Tests should
cover parser compatibility, API range/policy checks, forbidden packages, path
traversal rejection, infinite-loop cancellation, and keyboard focus. The game
should then be run to test both modes manually; tests alone are not sufficient
for a visible console feature.

No implementation, build, test, or game run is part of this design task.
