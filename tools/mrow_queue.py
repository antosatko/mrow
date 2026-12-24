"""Taking turns in a running Mrow, so that several sessions can test in one
game. Used by `tools/mrow.py`; manual: docs/scripting/queue.md.

Everybody who wants a turn puts a ticket into the game's folder and waits
until it is the oldest one. A lock is held during the turn, which the system
lets go of if the holder dies. While the owner of the game uses it directly,
it is kept for them a little longer than each command takes.
"""

import contextlib
import fcntl
import json
import os
import time

import mrow_game as mrow
from mrow_game import GameError

# Seconds the game stays the owner's after a command of theirs.
KEPT = 45
# Set for scripts that run within a turn, which must not wait for another.
INSIDE = "MROW_TURN"


class GameGone(GameError):
    """The game closed before the turn came."""


def choose(name=None):
    """The game to queue in: the one named, this session's, or any other in
    this checkout that is not private. None if there is none."""
    alive = [game for game in mrow.games() if mrow.running(game)]
    fitting = [game for game in alive
               if (game["name"] == name if name else True)
               and (game["owner"] == mrow.OWNER or not game.get("private"))
               and not closing(mrow.Game(game))]
    if name and not fitting:
        raise GameError(f"no game {name} takes tests")
    return max(fitting, default=None,
               key=lambda game: (game["owner"] == mrow.OWNER, game["started"]))


def tickets(game):
    """Those waiting or at it, oldest first. Tickets of the dead are dropped."""
    found = []
    for file in sorted((game.folder / "queue").glob("*.json")):
        with contextlib.suppress(OSError, ValueError):
            ticket = json.loads(file.read_text())
            if os.path.exists(f"/proc/{ticket['pid']}"):
                found.append(ticket)
            else:
                file.unlink(missing_ok=True)
    return found


def keep(game):
    """Keeps the game for its owner, who is using it."""
    if game.record["owner"] == mrow.OWNER and os.environ.get(INSIDE) != game.name:
        (game.folder / "kept").write_text(str(time.time() + KEPT))


def kept(game):
    """Seconds the game is still kept for its owner."""
    with contextlib.suppress(OSError, ValueError):
        return max(0.0, float((game.folder / "kept").read_text()) - time.time())
    return 0.0


def close_when_done(game):
    """Closes the game once nobody waits; the number of those who do."""
    waiting = len(tickets(game))
    if waiting:
        (game.folder / "closing").touch()
        (game.folder / "kept").unlink(missing_ok=True)
    return waiting


def closing(game):
    return (game.folder / "closing").exists()


@contextlib.contextmanager
def turn(game, what, direct=True, patience=1800):
    """Waits for a turn and holds it. `direct` is the owner working by hand,
    who goes before queued tests while the game is kept for them."""
    if os.environ.get(INSIDE) == game.name:
        yield None
        return
    folder = game.folder / "queue"
    folder.mkdir(exist_ok=True)
    number = f"{time.time_ns()}-{os.getpid()}"
    ticket = {"number": number, "pid": os.getpid(), "owner": mrow.OWNER,
              "what": what, "direct": direct}
    file = folder / f"{number}.json"
    partial = file.with_suffix(".new")
    partial.write_text(json.dumps(ticket))
    partial.rename(file)
    end, said = time.time() + patience, None
    try:
        with open(game.folder / "turn", "w") as lock:
            while True:
                if not mrow.running(game.record):
                    raise GameGone(game.died())
                left = kept(game)
                before = [other for other in tickets(game) if other["number"] < number]
                if direct:
                    # Queued tests let the owner go first while it is kept.
                    before = [other for other in before if other["direct"] or not left]
                    left = 0
                if not before and not left:
                    with contextlib.suppress(BlockingIOError):
                        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                        break
                if time.time() > end:
                    raise GameError(f"no turn within {patience:.0f} s")
                if said != len(before):
                    said = len(before)
                    print(f"waiting in {game.name}: {said} before this"
                          + (", and its owner is using it" if left else ""), flush=True)
                time.sleep(0.2)
            yield ticket
    finally:
        file.unlink(missing_ok=True)
        if closing(game) and not tickets(game):
            game.stop()
