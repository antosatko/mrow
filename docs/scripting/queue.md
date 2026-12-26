# Sharing a game: queued tests

Starting a game takes most of a minute and gigabytes of memory. When one is
running already, whoever started it, add your test to it instead:

    tools/mrow.py games                        # who runs what, and what waits
    tools/mrow.py queue scripts/scratch/mine.rs
    tools/mrow.py queue --start mine.py forest # starts a game if none takes tests

`queue` waits for its turn, first come first served, and then behaves like
`run`: the script's output is printed and its result is the exit code. Run it
in the background and go on working; several at once simply line up.

- **A clean start.** Before each test the save is loaded again, so nothing of
  the test before is left: scripts, spawned things, controls, camera,
  weather, hour, cheats, speed of time and changed `tune` numbers.
- **A time limit.** `--timeout` (120 seconds) ends a test that hangs, so it
  cannot hold up the rest.
- **Your own pictures.** Those a queued Python script takes go to a folder of
  its own, as the paths printed show. A WebAssembly script names its paths.
- **The owner first.** While the session that started the game uses it by hand
  (`do`, `shot`, `run`, …), it is kept for that session until 45 seconds after
  its last command. `start --private` takes no tests from others at all.
- **Closing.** `stop` lets the tests queued finish and then closes the game;
  `--now` does not wait.

A script that does not compile takes no turn. If the game closes while you
wait, `queue` ends with an error, or with `--start` finds or starts another.

## When you need your own game

A queued test runs in the build and with the settings of that game. `queue`
prints both the commit and when it was built. Start your own (`start`) if

- your test is about Rust code you changed and built since,
- it needs other settings, another save or Adventure, or
- you want to work by hand for a while.

Games are shared within one checkout; a worktree has its own.
