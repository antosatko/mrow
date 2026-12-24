# Events and the dev server

## Listening

`listen` prints one JSON object a line, as things happen, so an agent can watch
it in the background and be told at once instead of asking again and again:

    tools/mrow.py listen
    tools/mrow.py listen --only hit,wrecked,error
    tools/mrow.py listen --until arrived --seconds 60    # waits; 3 if it did not
    tools/mrow.py listen --on hit=repair --on 'wrecked=seed 7'

`--on` runs a console line the moment an event comes.

| Event | When | With it |
| --- | --- | --- |
| `state` | The game changed screens | `app` |
| `arrived` | A teleport ended on loaded land | |
| `hit`, `wrecked` | The car took a blow, or its last | `impact`, in m/s |
| `paused` | A window opened, or the last closed | `on` |
| `console` | A search in the background ended | `line`, `outcome` |
| `log` | A WebAssembly script logged a line | `script`, `text` |
| `script` | One changed: running, ticking, finished, failed | `script`, `state` |
| `error` | An error or panic in the game's log | `text` |
| `exit` | The game closed or crashed | `how` |

The game's own events carry a number `n`. `listen --after N` begins with that
one, so nothing is missed between two commands. Add new kinds where they
happen with `Events::tell` (`crates/mrow-script/src/events.rs`).

## The dev server

    tools/mrow.py dev scripts/scratch/mine.rs
    tools/mrow.py dev scripts/scratch/mine.rs --on hit=repair
    tools/mrow.py dev --assets             # also while exporting from Blender

`dev` runs until stopped. Whenever a script is saved it compiles it and
replaces the running one, about a second later; Python scripts start anew.
With `--assets`, changed files in `assets/` are loaded again. It prints the
events above and its own: `loaded`, `reloaded`, `compile-error` with the
compiler's words, `refused`, `ended`, and `did` for what `--on` ran.

**An agent's loop:** start `dev` as a background task whose lines are
delivered to you (Claude Code: the Monitor tool), then only edit the script.
Each save answers with `loaded` or `compile-error`, then the script's own
`log` lines and `ok`/`FAIL` checks, then `script … finished` or `failed`.
