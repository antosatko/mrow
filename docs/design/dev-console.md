# Developer console shell

Status: design only. This document specifies the shell; it does not implement it.

## Purpose and scope

The current 60-character command field cannot support reusable scripts. The target
is **one command-oriented shell** that blends commands and scripting without an
external programming language:

- Existing commands remain statements: `tp spires`, `god on`, `speed 120`.
- Small native shell features add variables, conditions, loops, functions, and
  output. There is no Rhai, Lua, embedded general-purpose language, or
  `command("...")` wrapper.
- Commands work inside shell blocks and functions just as they do at the top
  level. For example, a loop can contain `scrap 100` directly.

This is a developer tool, not an OS shell or a general-purpose language. It does
not expose arbitrary ECS access, process execution, networking, or unrestricted
file access. It is not available in player builds.

## Shell syntax

### Commands

A command line uses the existing grammar unchanged:

```text
tp spires
tp 2054 -3080
god on
speed 120
&tp rivercity
```

The existing command parser remains the authority for command names and
arguments. The shell parser only recognizes the native statements below and
delegates command statements to that parser.

### Variables and values

```text
let target = "spires"
let velocity = 120
let enabled = true

tp $target
speed $velocity
```

- `let name = expression` creates or replaces a top-level variable.
- `$name` references a variable. Names contain letters, digits, and underscores,
  and cannot start with a digit.
- Values are strings, finite numbers, booleans, and the read-only query values
  listed below. Strings in expressions use quotes; command arguments retain the
  existing bare-word syntax.
- `#` starts a comment outside a quoted string.

### Read-only queries

A small fixed set of dotted queries supplies values to scripts:

| Query | Value |
| --- | --- |
| `car.position` | Map with `x`, `y`, and `z` fields |
| `car.durability` | Map with `current` and `max` fields |
| `world.seed` | Number |
| `world.time_scale` | Number |
| `weather` | String |

Property access uses dots: `let p = car.position` followed by `$p.x` or `$p.z`.
Queries are read-only and do not spawn entities or mutate gameplay.

### Expressions

Expressions support literals, `$variables`, query paths and their properties,
parentheses, arithmetic (`+`, `-`, `*`, `/`), comparisons (`==`, `!=`, `<`, `<=`,
`>`, `>=`), and boolean `and`, `or`, and `not`. They do not provide arbitrary
function calls or raw engine access.

### Conditions and loops

Blocks use braces, with one statement per line:

```text
if car.durability.current < 50 {
    repair
} else {
    echo "Durability is okay"
}

for $i in 1..3 {
    scrap 100
}

while $enabled {
    echo "Still enabled"
    let enabled = false
}
```

- `if <expression> { ... } else { ... }` is the conditional form; `else` is
  optional.
- `for $name in <start>..<end> { ... }` is an inclusive numeric range. The loop
  variable is local to the loop.
- `while <expression> { ... }` repeats while the expression is true. The same
  execution limits and Stop behavior apply, so an infinite loop cannot hang the
  game.

### Functions

Functions are shell functions, not calls into another language:

```text
fn goto(target) {
    tp $target
}

goto "spires"
```

- `fn name(param, ...) { ... }` declares a function. Parameters and variables
  declared inside a function are local to it.
- A function is invoked directly by name, like a command: `goto "spires"`.
- Functions can read top-level variables and their own locals. They cannot
  override built-in command names.
- `return` exits the current function. It is an error outside a function.
- Declared functions remain available until **Reset session** or a new drive.

### Output

```text
echo $target
echo car.position
```

`echo` is a native shell builtin that writes a value to the console log. Existing
commands keep their current outcome wording.

## Request and execution flow

```text
BSN unified editor
        |
        v
ConsoleRequest { text }
        |
        v
Shell parser
        |---- native statement: let / if / for / while / fn / echo
        |---- command statement -> existing command parser
        |
        v
Shell evaluator -> read-only queries + shared gameplay operations
        |
        v
ConsoleLog -> ConsoleViewModel -> BSN output
```

There is no mode tag and no second command dispatcher. A command inside a loop or
function uses the same parser, policy checks, gameplay operations, and log
outcomes as a top-level command. The UI never executes input or mutates gameplay.

## Crate and module boundaries

| Area | Responsibility |
| --- | --- |
| `mrow-core` | Console-owned storage paths only (history and script library). No scripting engine dependency. |
| `gameplay/console.rs` | Plugin wiring, requests, structured log entries, and session lifecycle. |
| `gameplay/console/runtime.rs` | Native shell parser/evaluator, persistent scope, limits, cancellation, and errors. |
| `gameplay/console/command.rs` | Existing legacy command parser, reused for every command statement. |
| `gameplay/console/queries.rs` | The fixed read-only query set and its value DTOs. |
| `gameplay/console/background.rs`, `search.rs`, `pace.rs` | Existing bounded background search behavior. |
| `mrow-ui` | Optional reusable multiline editor and completion widgets, authored with BSN. |
| `game-ui/console.rs` | Unified input state, history, completion, and ViewModel projection. |
| `game-ui/screens/console.rs` | The BSN window, editor, output, and toolbar. |
| `src/app` | Feature-gated plugin composition only. |

The gameplay crate owns execution and gameplay models. The UI crate owns input,
navigation, and presentation. Neither crate constructs the other's entities.

## Window and interaction

Use the existing `game_window` owner with `UiLayer::Console`, preferably a large
window. The layout is:

1. A scrollable output log with severity and source information.
2. One multiline editor accepting commands and native shell statements.
3. A toolbar with **Run**, **Stop**, **Reset session**, **Clear**, and script
   library **Load**/**Save** controls.
4. A status line showing runtime state and limits.

All controls are inside the Carbon window and have appropriate `TabIndex` and
`FocusIndicator` behavior. The editor must not trap Tab: Tab and Shift+Tab move
between controls; indentation can use separate editor shortcuts.

- The existing rebindable Console action toggles the window; Escape keeps its
  fixed close behavior.
- Enter submits; Shift+Enter inserts a newline for a multiline script.
- Up/Down recall history for single-line input and move the cursor in a multiline
  editor; a history control remains available.
- Completion offers command names, shell keywords, variables, and query paths
  without imperatively spawning UI.
- Output follows the newest entry only while the reader is already at the end;
  otherwise the reader's scroll position is preserved.

Window chrome and help text go in `assets/strings/en.json`. Shell output and
syntax errors are developer diagnostics and are shown verbatim.

## Runtime and session

- The native parser reads the whole submission before execution. Errors include
  line/column information where available.
- One scope persists across submissions for top-level variables and functions.
  **Reset session**, loading a new world, or leaving a drive clears it.
- Execution is cooperative and bounded on the main thread. A step/time budget and
  cancellation checks prevent infinite loops or long-running input from blocking
  the render loop. Stop takes effect at the next checkpoint.
- Proposed defaults are 100,000 source characters, 1,000,000 execution steps,
  16 MiB shell values, and 25 ms per submission. These are tunable tool limits.
- Output is capped (for example 500 entries and 200 KB), and history is capped
  (for example 100 entries). Excess output is discarded with a visible notice.
- Shell failures are reported in the log and do not panic the game. A fatal
  runtime error resets the scope before the next submission.
- There is no general worker-thread script API. Existing explicit background
  commands such as `&tp` retain their current behavior.

## Gameplay policy and safety

- Every command statement, including one inside a block or function, passes the
  same central policy checks as the existing console: race restrictions,
  `NoEnemies`, world transitions, map export, and teleport loading holds.
- Physics remains paused while an overlay is open. Shell input is not read in
  `FixedUpdate`; gameplay requests run in the normal Update flow.
- The shell has no access to `World`, `Commands`, `Query`, `AssetServer`, a
  general `Storage`, unrestricted paths, processes, sockets, or environment
  variables. Its only mutation interface is the existing command set.
- Player builds contain neither the shell nor the console window and do not
  handle the Console action. The saved keybind ID remains stable.
- Source, execution, output, history, and library sizes are bounded. Scripts are
  trusted developer input and are never auto-run from saves or downloaded content.

## Persistence and lifecycle

- One unified input history is persisted through `Storage` using atomic writes;
  it is not executed automatically.
- The script library contains plain-text native shell files in a console-owned
  folder. Names are validated identifiers, never absolute paths or `..` paths.
  Load and save use the same size limits and atomic-write behavior as other data.
- On Loading or leaving a drive: cancel active work, clear the shell scope and
  transient log state, and preserve only persistent history and library files.
  Existing cheat resets remain unchanged.
- The console log is not part of the game save format.

## Design sequence and verification

A future implementation should proceed in separate, reviewable pieces:

1. Feature-gated module/request/log boundaries and shared command operations.
2. Native shell parser/evaluator, queries, persistent scope, and limits.
3. One BSN editor with toolbar, history, completion, and projection.
4. History/library persistence, help strings, and documentation.
5. Checks and in-game validation.

Verification must include `cargo fmt --check`, `cargo check`, and `cargo test`,
plus a player-build feature check. Tests should cover legacy command
compatibility, variable expansion, direct commands inside loops/functions,
query read-only behavior, policy checks, cancellation, and keyboard focus. The
game should then be run to test commands and shell scripts together manually.

No implementation, build, test, or game run is part of this design task.
