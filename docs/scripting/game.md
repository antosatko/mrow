# The scratch game

`start` never touches the player's data. It uses a folder of its own under
`target/mrow-play/<name>/`: settings, saves, log and pictures. It is silent,
windowed, on the cheapest graphics and in Zen, where no raiders come.

    tools/mrow.py build                    # when Rust code changed
    tools/mrow.py start                    # waits for free memory first
    tools/mrow.py start night --tp forest --set shadows=high --set render-scale=100
    tools/mrow.py start fight --mode adventure --seed 42
    tools/mrow.py start old --save path/to/quicksave.txt
    tools/mrow.py games
    tools/mrow.py stop

- **One game at a time.** Two would slow the machine for everyone, so `start`
  waits until no other runs, whoever started it, the user's own included
  (`--wait SECONDS`, 300 by default). Never start the game around this, with cargo or by hand.
  [Queue](queue.md) your test in the running one instead.
- **Your session's game.** Commands go to the newest game your session
  started. `--game NAME` before the command picks another of yours. In games of
  other sessions you can only [queue tests](queue.md).
- A game nobody has asked anything for 15 minutes closes itself
  (`--idle MINUTES`). Still, `stop` it when you are done.
- `start NAME --keep` keeps the files the last game of that name wrote, such as
  records and the journal, to test that they last. Its settings and drive still
  start afresh.
- `--binary` runs another build, such as a worktree's or a player's bug.

## You at the keyboard

The game ignores the keyboard, mouse, controllers and wheels, does not catch
the pointer, and drives on when its window loses focus. Only the window's own
buttons work: minimise, maximise and close. Scripts still press keys and point
with `mrow.press`, `mrow.menu`, `mrow.mouse` and `mrow.look`. To join in:

    tools/mrow.py start --set player-input=true   # keyboard, mouse, controllers
    tools/mrow.py start --set focus-pause=true    # pause when the window loses focus

## Settings

A scripted game always runs on the lowest settings, with every graphics
feature off: other work goes on on the same machine. Turn on only what the
test is about, by its name in `settings.txt`:

    tools/mrow.py start --set shadows=high
    tools/mrow.py start --set grass=true --set grass-density=60 --set render-scale=100

The land reaches only 3 chunks (`view-distance`, up to 12), drawn at half the
window's resolution (`render-scale`). A picture that lacks shadows, grass or
far land is therefore no bug. An unknown name is refused, with the list of
those there are; a value the game does not know leaves its own default, so
take values from the game's `settings.txt`. `SETTINGS` in
`tools/mrow_game.py` holds the defaults; a new graphics setting must be added
there, switched off.
