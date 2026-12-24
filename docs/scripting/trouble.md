# When it does not work

| It says | Then |
| --- | --- |
| `no such game is running` | `start` one; it may have closed after 15 idle minutes |
| `belongs to another session` | `queue` a test in it, or start your own |
| `another game is still loading` | `start` waits for it by itself; pass a longer `--wait` |
| `only … MB of memory free` | Others are running games or builds; wait, do not stop theirs |
| `is not built` | `tools/mrow.py build` |
| `no method mrow.…` or a missing feature | The game is older than the sources: `build`, then `start` |
| `not in a drive but in …` | `call mrow.play` from the main menu |
| `waited 120 s for the land to load` | See `log`; a window that is open pauses the game (`state paused`) |
| `scripts have no operating system` | The script used a clock, `HashMap`, `println!` or files |
| `no WebAssembly target is installed` | `rustup target add wasm32-unknown-unknown` |
