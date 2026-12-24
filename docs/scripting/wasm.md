# WebAssembly scripts

One Rust file, compiled in about a second without cargo:

    use mrow::*;

    mrow::script!(run, fixed);

    fn run() {
        teleport("road");
        command("speed 90");
        wait(2.0);
        check!(car().kmh > 20.0, "still rolling at {:.0} km/h", car().kmh);
    }

    fn fixed(dt: f32) {
        push([0.0, 3.0 * dt, 0.0]);
    }

`script!` names which of these the file has:

| Function | Runs | May `wait` |
| --- | --- | --- |
| `run()` | Once, from top to bottom, over as many frames as it needs | yes |
| `update(dt: f32)` | Every frame | no |
| `fixed(dt: f32)` | Every physics step; not while paused | no |

- `log!` writes to the script's log, like `println!`, which itself does not
  work here. `check!(condition, "what {}", value)` logs `ok` or `FAIL`; when
  `run` ends with a failed check, the script has failed.
- Helpers: `teleport`, `wait_ready`, `command`, `state`, `car`, `drive`,
  `brake`, `let_go`, `push`, `height`, `ray`, `spawn_box`, `despawn`, `shot`,
  `along`, `distance`. They are short; read `scripts/sdk/mrow.rs`.
- `ask(method, json)` calls any method in `mrow.help` and stops the script if
  it is refused; `call` returns the error instead. Answers read like
  `ask("mrow.ground", "{\"x\":1,\"z\":2}")["height"].number()`.
- Keep what lasts between frames in a `static` `Mutex` or atomic, as `tick.rs`
  does. Loading the script again starts it afresh.
- What a script spawned goes when it stops or is replaced.

`run` ends with code 0 if all went well and 1 if the script failed. A script
with `update` or `fixed` goes on for `--ticks` seconds after `run` ends, then
is stopped; `--keep` leaves it running until `unload`.

## Limits

A script has no files, clock, network, threads or random numbers, and so no
`HashMap` (use `BTreeMap`). It may use 64 MB. `run` is paused and goes on next
frame when it computes for long; `update` and `fixed` are stopped as stuck.
Each call is JSON, so keep it to tens of calls a step, not thousands.

## The interface

Any language that compiles to a plain WebAssembly module will do. It must
export `memory`, `mrow_abi() -> i32` returning 1, and at least one of
`mrow_run()`, `mrow_update(f32)` and `mrow_fixed(f32)`. From the module `mrow`
it may import:

| Function | Does |
| --- | --- |
| `log(at, length)` | Logs that text |
| `call(at, length) -> i32` | Takes `{"method": …, "params": …}`; returns the answer's length |
| `take(at)` | Writes the answer there: `{"ok": …}` or `{"error": "…"}` |
| `wait(f32)` | Goes on after that many seconds of game time; only in `mrow_run` |

`run` and `mrow.script.load` take such a `.wasm` file as it is.
