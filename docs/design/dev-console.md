# Developer console scripting shell

Status: design only. This document specifies the shell; it does not implement it.

## Purpose and scope

The current 60-character command field cannot support reusable scripts. The target
is **one unified console** that blends both forms of input:

- A lone legacy command such as `tp fjord` or `god on` keeps working unchanged.
- A program can use the scripting language for variables, functions, loops,
  conditions, and world inspection or manipulation.
- Inside a program, `command("...")` invokes a legacy command as a first-class
  operation. This lets commands and code appear in the same submission and lets
  commands run inside loops or conditionals.

There is no separate Command or Script mode and no mode selector. The parser
uses an explicit rule rather than guessing: an exact legacy command is shorthand;
anything else is a program. Mixed programs use `command("...")` for commands.

It is a developer tool, not an OS shell: no arbitrary ECS access, process
execution, networking, or unrestricted file access. It is not available in
player builds.

## Decisions

| Decision | Specification |
| --- | --- |
| Language | Rhai, embedded as a pure-Rust scripting engine. Use a raw engine with no default packages; register only the safe standard modules and game API used here. |
| Availability | A `dev-console` feature, enabled by the existing `tools` feature and excluded from player builds. The scripting dependency is optional and workspace-declared. |
| Execution | Submissions run on the game main thread in bounded execution. They never receive `World`, `Commands`, a `Query`, or a physics context. |
| Compatibility | An exact legacy command retains its existing grammar and behavior. Otherwise the input is compiled as a program. `command("...")` is the explicit in-program command form. |
| UI | The existing Carbon/`UiLayer::Console` window remains the only console UI, with one editor for both forms. All hierarchy is authored with BSN. |
| Background work | The existing `&tp` search and map export remain explicit background commands. General-purpose background scripts are outside this shell's first version. |

Rhai is pure Rust and can omit OS-oriented default packages; another engine would
only require a runtime adapter change.

## Unified input rules

1. Trim the input using the existing console rules.
2. If the **entire** input exactly matches the legacy grammar, execute it through
   the legacy parser. This includes the existing `&` prefix.
3. Otherwise compile the input as a program. Within that program, call
   `command("legacy command text")` to run a legacy command.
4. A command called this way uses the same parser, policy checks, gameplay
   operations, and log outcomes as the shorthand form. It can appear inside
   loops and conditionals and runs each time that control flow reaches it.
5. A mixed submission must use `command("...")`; for example, a line containing
   `tp fjord` followed by other code is not silently split into two languages.

This keeps the boundary unambiguous while allowing both forms in one console.

## Request and data flow

```text
BSN unified editor
        |
        v
ConsoleRequest { text }
        |
        v
Gameplay console runtime
        |---- exact legacy shorthand -> legacy parser
        |                                  |
        |                                  v
        |                         shared gameplay operations
        |
        +---- compile program -> bounded execution
                                      |
                                      v
                         ScriptApi + command("...")
                                      |
                                      v
                              shared gameplay operations
                                      |
                                      v
                                ConsoleLog
                                      |
                                      v
                         ConsoleViewModel -> BSN output
```

`ConsoleRequest` needs no mode tag. Legacy outcomes remain structured for
localization; program output carries text, severity, and source location. Log
entries record their origin. The UI never executes input. Current command bodies
must share internal gameplay operations with `ScriptApi` to prevent drift.

## Crate and module boundaries

| Area | Responsibility |
| --- | --- |
| `mrow-core` | Console-owned storage paths only (history and the script library). No scripting engine or gameplay dependency. |
| `gameplay/console.rs` | Plugin wiring, requests, structured log entries, and session lifecycle. |
| `gameplay/console/runtime.rs` | Unified input classification, engine ownership, persistent scope, compilation, limits, cancellation, and error conversion. |
| `gameplay/console/api.rs` | The explicit script-facing API, including `command("...")`, and its validated DTOs. |
| `gameplay/console/command.rs` | Existing legacy parser, shared by shorthand and `command("...")`. |
| `gameplay/console/background.rs`, `search.rs`, `pace.rs` | Existing bounded background search behavior. |
| `mrow-ui` | Optional reusable multiline editor and completion widgets, authored with BSN and independent of gameplay. |
| `game-ui/console.rs` | Unified input state, history, completion state, and ViewModel projection; split further if it approaches the file-size limit. |
| `game-ui/screens/console.rs` | The BSN window, editor, output, and toolbar. |
| `src/app` | Feature-gated plugin composition only. |

The gameplay crate owns execution and gameplay models. The UI crate owns input,
navigation, and presentation. Neither crate constructs the other's entities.

## Window and interaction

Use the existing `game_window` owner with `UiLayer::Console`, preferably a large
window so the editor and output remain usable together. The layout is:

1. A scrollable output log with severity and source information.
2. One multiline editor accepting legacy shorthand or a program.
3. A toolbar with **Run**, **Stop**, **Reset session**, **Clear**, and script
   library **Load**/**Save** controls.
4. A status line showing the detected input kind, runtime state, and limits.

All controls are inside the Carbon window and have appropriate `TabIndex` and
`FocusIndicator` behavior. The editor must not trap Tab: Tab and Shift+Tab move
between controls; indentation can use separate editor shortcuts.

Keyboard behavior:

- The existing rebindable Console action toggles the window. Escape retains its
  fixed close behavior.
- Enter submits; Shift+Enter inserts a newline for a multiline program.
- Up/Down recall history for single-line input and move the cursor in a multiline
  editor; a history control remains available.
- Tab completion offers command names, API names, and enum keys without
  imperatively spawning UI. Editor-local keys never become global gameplay actions.
- Output follows the newest entry only while the reader is already at the end;
  otherwise the reader's scroll position is preserved.

Window chrome and help text go in `assets/strings/en.json`. Script output and
syntax errors are developer diagnostics and are shown verbatim, not translated.

## Runtime and session

- Each submission is classified before execution. Legacy shorthand uses the
  existing parser; programs are compiled first. Errors include source locations
  where available.
- One scope persists across program submissions for reusable functions and
  variables. Legacy shorthand does not disturb it.
- **Reset session** discards the scope and cancels script-owned work. Loading a
  new world or leaving a drive also resets it. Saved scripts contain source text
  only; arbitrary runtime scope is never serialized into a save game.
- Execution is cooperative and bounded on the main thread. A progress hook checks
  cancellation and operation use. Stop takes effect at the next check; a program
  cannot block the render loop indefinitely.
- Proposed defaults are 100,000 source characters, 1,000,000 operations, 16 MiB
  script memory, and 25 ms of execution per submission. These are tunable tool
  limits, not gameplay rules.
- Output is capped (for example 500 entries and 200 KB per session), and the
  unified history is capped (for example 100 entries). Excess output is discarded
  with a visible notice rather than growing without bound.
- Program failures are reported in the log and do not panic the game. A fatal
  runtime error resets the scope before the next submission.

There is no general script timer or worker-thread API in this version. A program
that needs simulation should close the console and use the normal gameplay loop;
the existing explicit background commands remain available as shorthand or via
`command("&tp ...")`.

## Script API

The API is a set of narrow functions and read-only DTOs, not raw Bevy types.
Numbers are finite and range-checked at the boundary. Entity handles are opaque
IDs accompanied by kind information; they are not general component access.

| Namespace | Functions / values | Purpose |
| --- | --- | --- |
| Console globals | `print(...)`, `clear()`, `help(topic?)`, `command(line)` | Output, log clearing, API help, and legacy command invocation. |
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
API failures throw a descriptive program error rather than returning a panic or
a partial mutation. `command(line)` reports legacy parse or policy failures as a
descriptive command error.

Examples of the intended unified style:

```text
command("tp fjord");
command("god on");

let start = car.position();
for i in 0..3 {
    command("scrap 100");
}
print(start);
```

A lone command remains just as simple:

```text
tp fjord
```

A program can use ordinary language control flow around the API calls. It cannot
call `std::fs`, spawn processes, open sockets, read environment variables, load
arbitrary modules, or add/remove arbitrary components.

## Legacy commands and gameplay policy

The legacy parser and user-facing wording are preserved for shorthand and for
`command("...")`. In particular, `&tp <target>` retains its pace-limited
background search and Stop behavior.

Both entry paths share a central policy check before a mutation is accepted:

- Cheat-like operations follow the existing race restriction (`NotInRace`).
- Enemy operations report `NoEnemies` when the current mode has no enemies.
- `new_seed` follows the existing `ChosenSeed` and Loading transition.
- Map export and teleport search use the existing job and loading-hold machinery.
- Physics remains paused while any overlay is open. Programs do not read input in
  `FixedUpdate`; gameplay requests are carried out in the normal Update flow.

Read-only inspection is allowed where the current mode permits it. Every mutating
API function and every `command("...")` call performs the same validation as its
legacy counterpart.

## Persistence and lifecycle

- One unified input history is persisted through `Storage` using atomic writes;
  it is not executed automatically.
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
- No program receives `World`, `Commands`, `Query`, `AssetServer`, a general
  `Storage`, or unrestricted paths. API wrappers expose only the operations above.
- `command("...")` cannot bypass those restrictions: it accepts only the existing
  legacy command grammar and the same gameplay policy checks.
- Source, memory, operation, time, output, history, and library sizes are bounded.
  Stop and world transitions cancel work at cooperative checkpoints.
- Programs are trusted developer input, not a security boundary for untrusted
  content. Do not execute programs embedded in saves or downloaded content.

## Design sequence and verification

A future implementation should proceed in separate, reviewable pieces:

1. Feature-gated module/request/log boundaries and shared gameplay operations.
2. Unified input classification, bounded runtime, persistent scope, and API.
3. One BSN editor with toolbar, history, completion, and projection.
4. History/library persistence, help strings, and documentation.
5. Checks and in-game validation.

Verification for the implementation must include `cargo fmt --check`,
`cargo check`, and `cargo test`, plus a player-build feature check. Tests should
cover legacy shorthand compatibility, mixed submissions, `command("...")` inside
loops, API range/policy checks, forbidden packages, path traversal rejection,
infinite-loop cancellation, and keyboard focus. The game should then be run to
test commands and programs together manually; tests alone are not sufficient for
a visible console feature.

No implementation, build, test, or game run is part of this design task.
