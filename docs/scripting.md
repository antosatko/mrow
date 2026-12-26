# Scripting the running game

How to try something in Mrow without building it again: start a scratch game
once, then drive, look, listen and script it while it runs. For agents and
people alike.

    tools/mrow.py start --tp road          # a scratch game, ready to use
    tools/mrow.py shot '.@-8:3:0:-8'       # a picture from behind the car
    tools/mrow.py new probe                # a starter script to change
    tools/mrow.py run scripts/scratch/probe.rs
    tools/mrow.py stop

Scripted games run on the lowest settings with every graphics feature off,
unless `--set` asks for one.

On Windows put `python` before each of these commands.

## Which file to open

Open only the one you need. `tools/mrow.py COMMAND --help` and
`tools/mrow.py call mrow.help` answer most questions about parameters.

| You want to | Use | Read |
| --- | --- | --- |
| Start, build or stop a game; choose settings, seed, save | `start`, `build`, `stop` | [game.md](scripting/game.md) |
| Run a test in a game that is already running, also another session's | `queue` | [queue.md](scripting/queue.md) |
| Look at a place, a model or an effect | `shot` | [looking.md](scripting/looking.md) |
| Set something once: hour, weather, a `tune` number | `do` | [asking.md](scripting/asking.md) |
| Know what the game thinks | `state`, `near`, `call` | [asking.md](scripting/asking.md) |
| Be told when something happens, and react | `listen` | [events.md](scripting/events.md) |
| Work on a script or an asset with the game running | `dev` | [events.md](scripting/events.md) |
| Repeat steps, compare pictures, collect numbers | a Python script | [python.md](scripting/python.md) |
| Act every frame or physics step, or time things exactly | a WebAssembly script | [wasm.md](scripting/wasm.md) |
| Follow a worked example | | [recipes.md](scripting/recipes.md) |
| Understand an error | | [trouble.md](scripting/trouble.md) |
| Change how scripting works, or plan for mods | | [design/scripting.md](design/scripting.md) |

Python runs outside: each call takes about a frame, and the game moves on
between calls. WebAssembly runs inside: any number of calls happen within the
same frame, and `wait` counts game time, so its results repeat better. Neither
replaces building when the game's own Rust code changes.

## Starters

`tools/mrow.py new` lists them, and `new NAME [FILE]` copies one, into
`scripts/scratch/` (which git ignores) unless told where. Start from the
nearest one rather than from nothing.

| Starter | Take it to |
| --- | --- |
| `probe.rs` | Go somewhere, do something, check the outcome |
| `tick.rs` | Try a rule or a force every physics step |
| `obstacle.rs` | Crash into things |
| `model.py` | See a model from all sides, without placing it in the world |
| `compare.py` | Compare one view with different numbers, hours or weather |
| `tour.py` | Check many places for errors, falls and slow frames |
| `react.py` | Follow events and answer them |

Put a script worth keeping in `scripts/starters/`, with a first line that says
what it is for: `new` shows that line.

## Changing the tool

The tool is still in development and open to changes any session needs. Small
ones, such as a new method, option, starter or a clearer error, you make
yourself, in a commit of their own: methods the game answers are in
`crates/mrow-script/src/api.rs`, commands in `tools/mrow.py`, starting games
and taking turns in `tools/mrow_game.py` and `tools/mrow_queue.py`, what differs between Linux and
Windows in `tools/mrow_system.py`. Update the
topic file above in the same commit. Keep existing commands and methods
working, since other sessions use them. Ask the user first about changes to
what everyone relies on: one game at a time, how turns are taken, or the
default settings.
