# When it does not work

| It says | Then |
| --- | --- |
| `no such game is running` | `start` one; it may have closed after 15 idle minutes |
| `belongs to another session` | `queue` a test in it, or start your own |
| `a game is running already` | `queue` a test in it, or give `start` a longer `--wait` |
| `only … MB of memory free` | A game takes some 4.5 GB with its graphics memory, and `start` wants 5 GB. Wait for builds and other programs to end; do not stop them |
| `MROW_PORT and MROW_DATA are for tools/mrow.py` | The game was launched by hand; use `start` |
| `is not built` | `tools/mrow.py build` |
| `no method mrow.…` or a missing feature | The game is older than the sources: `build`, then `start` |
| `not in a drive but in …` | `call mrow.play` from the main menu |
| `waited 120 s for the land to load` | See `log`; a window that is open pauses the game (`state paused`) |
| `scripts have no operating system` | The script used a clock, `HashMap`, `println!` or files |
| `no WebAssembly target is installed` | `rustup target add wasm32-unknown-unknown` |
