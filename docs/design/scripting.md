# Scripting and the road to mods

The manual for using it is [../scripting.md](../scripting.md). This is how it
is built. It is part of the `tools` feature; builds for players have none of
it.

## Layers

| Part | Where |
| --- | --- |
| Command line and dev server | `tools/mrow.py` |
| Turns and the test queue: tickets, the lock, keeping a game for its owner | `tools/mrow_queue.py` |
| Python library: games, asking, events, compiling | `tools/mrow_game.py` |
| What differs between Linux and Windows: locks, processes, launching | `tools/mrow_system.py` |
| What scripts are written with | `scripts/sdk/` |
| Methods, events, the WebAssembly host | `crates/mrow-script/` |

`mrow-script` sits above gameplay and below the binary. It reads and changes
the game through gameplay's public models and `console::run_line`; gameplay
knows nothing of it.

`METHODS` in `api.rs` is the one list of what scripts can do. Each method takes
the world and JSON and returns JSON, and all three ways in lead there: the
command line, Python and WebAssembly. To add one, add a line there and a
function; `mrow.help`, the port and scripts have it at once.

## The port

With `MROW_PORT` set, the game serves Bevy's remote protocol (JSON-RPC over
HTTP) on that port of this machine only. Each game gets a port of its own, so
several can run. Without the variable nothing is opened. The protocol has no
password: while such a game runs, any program on the machine can talk to it.
In such a run Skein does not open the port Blender uses.

`mrow.events+watch` streams each frame's events. A reader too slow for it is
cut off; the Python side connects again and fetches what it missed by number.

A game with `MROW_PORT` or `MROW_DATA` set refuses to start unless
`tools/mrow.py` launched it (`refusal` in `mrow-script`), so that none gets
around taking turns and the memory check. The screenshot tour and recorded
drives may still set `MROW_DATA`.

A game quits when nobody asked it anything for `MROW_IDLE_QUIT` seconds.

A scripted run takes no input from the player and does not pause on losing
focus, unless `MROW_PLAYER_INPUT` and `MROW_FOCUS_PAUSE` are `1`
(`PlayerPresence` in gameplay's controls). `keys.rs` clears the player's input
messages as each frame begins, then delivers what scripts pressed, which it
keeps in a queue of its own until then; new input methods must send through
that queue (`tell`).

## WebAssembly

`wasmi` interprets scripts: plain Rust, quick to build, and able to suspend a
call. That is what the design rests on. A script asking for something suspends;
the host, an exclusive system holding the world, answers and resumes it. So
the script never holds the world, no unsafe code is needed, and `wait` is the
same suspension left until later, which lets `run` read from top to bottom.

`run` and `update` go after `GameplaySet::Simulation`, `fixed` in
`FixedUpdate`. Fuel bounds each stretch: `run` is sliced over frames, the
others fail. Memory is capped. The standard library's imports for an operating
system are answered with an error when used, so any installed WebAssembly
target of `rustc` will do.

Interpreted code is tens of times slower than native, and each call goes
through JSON. That suits rules and tests; whole systems belong in Rust.

## Towards mods

The sandbox, the versioned interface (`mrow_abi`) and removing what a script
made are there already. Before players' builds could load mods, these are
missing:

- A stable set of methods. Today's follow the game's needs for testing, and
  include some no mod should have (`mrow.shot` writes any path, `mrow.quit`,
  Bevy's `world.*`). Mods need an allowed list and a promise to keep it.
- Splitting `mrow-script`: the host without the port, which must stay out of
  players' builds.
- A `mods/` folder with a manifest (name, version, interface, what it may do),
  a list in the menus to switch them on, and mods noted in saves and records.
- Typed calls for what runs every step, in place of JSON.
- Events delivered to scripts, which today must ask each frame.
- Mods' own assets and strings.

The console's planned shell ([dev-console.md](dev-console.md)) is a separate
thing: short lines typed by hand in the game. Both run commands through the
same parser.
