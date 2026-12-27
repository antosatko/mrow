#!/usr/bin/env python3
"""Tries things in a running Mrow without building it again: `start` a
scratch game, then drive, look, listen and script it. Manual, with examples:
docs/scripting.md. Every command has --help."""

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import threading
import time

import mrow_game as mrow
import mrow_queue
import mrow_system as system
from mrow_game import CompileError, GameError

STARTERS = mrow.ROOT / "scripts" / "starters"
SCRATCH = mrow.ROOT / "scripts" / "scratch"


def show(value):
    """Numbers and text as they are, the rest as JSON, one entry a line."""
    if isinstance(value, dict):
        for key, entry in value.items():
            print(f"{key}: {json.dumps(entry)}")
    elif isinstance(value, list):
        for entry in value:
            print(json.dumps(entry))
    elif value is not None:
        print(value)


def told(event):
    print(json.dumps(event), flush=True)


# ------------------------------------------------------------------ games

def build(args):
    """Builds the game the way `start` wants it."""
    until = time.time() + args.wait
    while system.any_running("rustc"):
        if time.time() > until:
            raise GameError("something else is still compiling; try again later")
        time.sleep(3)
    aside = system.make_room(mrow.BINARY)
    command, options = system.polite(
        ["cargo", "build", "--profile", "quick", "--no-default-features",
         "--features", "tools", "--message-format", "short"])
    done = subprocess.run(command, cwd=mrow.ROOT, stderr=subprocess.PIPE, text=True, encoding="utf-8", **options)
    if aside and not mrow.BINARY.exists():
        shutil.copy2(aside, mrow.BINARY)  # It did not compile: keep what there was.
    lines = [line for line in done.stderr.splitlines() if "Compiling" not in line]
    print("\n".join(lines[-args.lines:]))
    return done.returncode


def stale(binary):
    """Whether Rust sources changed since the game was built."""
    built = pathlib.Path(binary).stat().st_mtime
    sources = [*mrow.ROOT.glob("src/**/*.rs"), *mrow.ROOT.glob("crates/*/src/**/*.rs")]
    return any(file.stat().st_mtime > built for file in sources)


def start(args):
    settings = dict(pair.split("=", 1) for pair in args.set)
    game = mrow.start(args.name, args.seed, args.mode, args.binary, settings,
                      args.save, args.idle * 60, not args.menu, args.private, args.keep,
                      wait=args.wait, race=args.race)
    if stale(game.record["binary"]):
        print("note: the sources are newer than this build (tools/mrow.py build)")
    print(f"{game.name} is running; log: {game.folder / 'log.txt'}")
    mrow_queue.keep(game)
    if args.tp:
        print(game.teleport(args.tp))


def games(_):
    for record in mrow.games():
        if mrow.running(record):
            whose = "yours" if record["owner"] == mrow.OWNER else "another session's"
            minutes = (time.time() - record["started"]) / 60
            print(f"{record['name']}: {whose}, {minutes:.0f} min, of {record['sources']}"
                  + (", private" if record["private"] else ""))
            for ticket in mrow_queue.tickets(mrow.Game(record)):
                print(f"  {'yours' if ticket['owner'] == mrow.OWNER else 'another'}: "
                      f"{ticket['what']}")


def stop(args):
    game = mrow.connect(args.game, args.force)
    if not args.now and (waiting := mrow_queue.close_when_done(game)):
        print(f"{game.name} closes after the {waiting} tests queued in it")
        return
    game.stop()
    print(f"{game.name} is closed")


# ----------------------------------------------------------------- asking

def state(args):
    value = args.on.state()
    for key in filter(None, (args.path or "").split(".")):
        if not isinstance(value, dict) or key not in value:
            raise GameError(f"{args.path} is not in the state")
        value = value[key]
    show(value)


def do(args):
    for line in args.line:
        if line.lstrip("&").split()[:1] == ["tp"]:
            print(args.on.teleport(line.lstrip("&")[2:].strip()))
        else:
            print(args.on.do(line))


def call(args):
    show(args.on.call(args.method, json.loads(args.params)))


def near(args):
    what = {"radius": args.radius, "limit": args.limit, "components": args.components}
    if args.name:
        what["name"] = args.name
    show(args.on.near(**what))


def log(args):
    pattern = args.pattern or (None if args.all else mrow.TROUBLE.pattern + "| WARN ")
    print("\n".join(args.on.log(pattern, args.last)))


def perf(args):
    show(args.on.frames(args.seconds))


def shot(args):
    paths = []
    args.on.call("mrow.hold", {"on": True})
    try:
        for view in args.view or ["."]:
            paths.append(args.on.shot(view, settle=args.settle))
            print(paths[-1], flush=True)
    finally:
        args.on.call("mrow.hold", {"on": False})
        args.on.call("mrow.camera")
    if args.sheet:
        print(sheet(paths, args.on.shots / "sheet.png", args.width))


def sheet(paths, out, width):
    """All pictures in one, two abreast, which is cheaper to look at."""
    code = """
import sys
from PIL import Image
out, width, *paths = sys.argv[1:]
width = int(width)
pictures = [Image.open(path).convert("RGB") for path in paths]
height = width * pictures[0].height // pictures[0].width
across = min(2, len(pictures))
sheet = Image.new("RGB", (across * width, -(-len(pictures) // across) * height))
for i, picture in enumerate(pictures):
    sheet.paste(picture.resize((width, height)), (i % across * width, i // across * height))
sheet.save(out)
"""
    for python in (sys.executable, "python3.10", "python3.11", "python3.13"):
        if shutil.which(python) and subprocess.run(
                [python, "-c", code, str(out), str(width), *map(str, paths)],
                stderr=subprocess.DEVNULL).returncode == 0:
            return out
    raise GameError("a sheet needs Pillow (pip install pillow)")


# ---------------------------------------------------------------- scripts

def new(args):
    """Copies a starter to change."""
    starters = {file.stem: file for file in sorted(STARTERS.iterdir())}
    if args.starter not in starters:
        for name, file in starters.items():
            text = file.read_text(encoding="utf-8").lstrip()
            about = text.removeprefix("//! ").removeprefix('"""').split("\n")[0].rstrip('"')
            print(f"{name:12} {file.suffix[1:]:3} {about}")
        if args.starter:
            raise GameError(f"no starter {args.starter}")
        return
    source = starters[args.starter]
    file = pathlib.Path(args.file) if args.file else SCRATCH / source.name
    file = file.with_suffix(source.suffix)
    if file.exists():
        raise GameError(f"{file} is already there; name another file")
    file.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, file)
    print(f"{file}\nrun it with: tools/mrow.py run {os.path.relpath(file)}")


def run_python(game, file, arguments, timeout=None):
    """Runs a Python script against the game, and returns how it ended."""
    paths = [str(mrow.ROOT / "tools"), os.environ.get("PYTHONPATH", "")]
    environment = os.environ | {"MROW_GAME": game.name, mrow_queue.INSIDE: game.name,
                                "MROW_SHOT_FOLDER": str(game.shots),
                                "PYTHONPATH": os.pathsep.join(filter(None, paths))}
    try:
        return subprocess.run([sys.executable, str(file), *arguments], env=environment,
                              timeout=timeout).returncode
    except subprocess.TimeoutExpired:
        raise GameError(f"{file.name} did not end within {timeout:.0f} s") from None


def script_file(name):
    file = pathlib.Path(name)
    if not file.exists():
        raise GameError(f"{file} is not there; tools/mrow.py new makes one")
    return file


def run(args):
    """Runs a script to its end; 0 if it went well."""
    game, file = args.on, script_file(args.file)
    if file.suffix == ".py":
        return run_python(game, file, args.arguments, args.timeout)
    name = game.load(file)
    end, after, ticking = time.time() + args.timeout, 0, None
    try:
        while True:
            now = game.script(name, after)
            after = now["next"]
            for line in now["log"]:
                print(line, flush=True)
            if now["state"] == "failed":
                return 1
            if now["state"] == "finished":
                return 0
            if now["state"] == "ticking":
                # `run` is over, but `update` or `fixed` goes on.
                if args.keep:
                    print(f"{name} goes on; stop it with: tools/mrow.py unload {name}")
                    return 0
                ticking = ticking or time.time() + args.ticks
                if time.time() > ticking:
                    return 0
            if time.time() > end:
                raise GameError(f"{name} did not end within {args.timeout:.0f} s")
            time.sleep(0.05)
    finally:
        if not args.keep and mrow.running(game.record):
            game.call("mrow.script.stop", {"name": name})


def queue(args):
    """Adds a test to a running game, whoever started it: waits for its turn,
    begins with a fresh world, and reports as `run` does."""
    file = script_file(args.file)
    if file.suffix == ".rs":
        mrow.compile_script(file)  # What does not compile takes no turn.
    args.keep = False
    while True:
        record = find_game(args)
        game = mrow.Game(record)
        try:
            with mrow_queue.turn(game, file.name, direct=False) as ticket:
                if ticket:
                    game.shots = game.folder / "shots" / ticket["number"]
                    game.restart()
                print(f"running in {game.name}, built from {record['sources']}", flush=True)
                args.on = game
                return run(args)
        except mrow_queue.GameGone:
            if not args.start:
                raise


def find_game(args):
    """The game to queue in; starts one if asked to and there is none."""
    mrow.PLAY.mkdir(parents=True, exist_ok=True)
    # Whoever comes second finds the game the first has started.
    with system.locked(mrow.PLAY / "starting"):
        if record := mrow_queue.choose(args.game):
            return record
        if not args.start:
            raise GameError("no game takes tests now; add --start to start one")
        print("starting a game, once no other runs", flush=True)
        return mrow.start(wait=1800).record


def unload(args):
    print(args.on.call("mrow.script.stop", {"name": args.name} if args.name else {}))


# -------------------------------------------------------------- listening

def reactions(pairs):
    """`hit=repair` as a table of console lines by event."""
    table = {}
    for pair in pairs:
        event, _, line = pair.partition("=")
        if not line:
            raise GameError(f"{pair}: write --on EVENT='console line'")
        table.setdefault(event, []).append(line)
    return table


def react(game, table, event):
    for line in table.get(event["event"], []):
        try:
            told({"event": "did", "line": line, "outcome": game.do(line)})
        except GameError as error:
            told({"event": "did", "line": line, "error": str(error)})


def listen(args):
    """Prints events, one JSON object a line, as they happen."""
    table = reactions(args.on_event)
    only = set(filter(None, args.only.split(",")))
    event = {}
    for event in args.on.events(args.seconds, after=args.after):
        if not only or event["event"] in only | {"exit", args.until}:
            told(event)
        react(args.on, table, event)
        if event["event"] == args.until:
            return 0
    if event.get("event") == "exit":
        return 1
    return 3 if args.until else 0


def dev(args):
    """The dev server: compiles and reloads scripts whenever they are saved,
    loads changed assets again, and prints every event meanwhile."""
    game, table = args.on, reactions(args.on_event)
    files = [pathlib.Path(file).resolve() for file in args.file]
    for file in files:
        if file.suffix not in (".rs", ".py") or not file.exists():
            raise GameError(f"{file} is no script")
    assets = mrow.ROOT / "assets"

    def stamps():
        found = {}
        for file in [*files, *mrow.SDK.glob("*.rs"), *(assets.rglob("*") if args.assets else [])]:
            try:
                if not file.is_dir():
                    found[file] = file.stat().st_mtime_ns
            except OSError:
                pass  # Replaced this moment; the next look finds it.
        return found

    def load(file):
        try:
            if file.suffix == ".py":
                told({"event": "ended", "script": file.stem, "code": run_python(game, file, [])})
            else:
                began = time.time()
                game.load(file)
                told({"event": "loaded", "script": file.stem,
                      "seconds": round(time.time() - began, 2)})
        except CompileError as error:
            told({"event": "compile-error", "script": file.stem, "text": str(error)})
        except GameError as error:
            told({"event": "refused", "script": file.stem, "text": str(error)})

    def watch():
        before = stamps()
        for file in files:
            load(file)
        while True:
            time.sleep(0.3)
            now = stamps()
            changed = [file for file, stamp in now.items() if before.get(file) != stamp]
            before = now
            if any(file.parent == mrow.SDK for file in changed):
                changed = [*files, *(file for file in changed if file.is_relative_to(assets))]
            for file in changed:
                if file in files:
                    load(file)
                elif file.is_relative_to(assets):
                    path = file.relative_to(assets).as_posix()
                    try:
                        game.call("mrow.reload", {"path": path})
                        told({"event": "reloaded", "asset": path})
                    except GameError as error:
                        told({"event": "refused", "asset": path, "text": str(error)})

    events = game.events()
    threading.Thread(target=watch, daemon=True).start()
    try:
        for event in events:
            told(event)
            react(game, table, event)
    finally:
        if mrow.running(game.record):
            for file in files:
                if file.suffix == ".rs":
                    game.call("mrow.script.stop", {"name": file.stem})
    return 1


# ---------------------------------------------------------------- command

def parser():
    top = argparse.ArgumentParser(description=__doc__)
    top.add_argument("--game", help="which game, if not this session's newest")
    top.add_argument("--force", action="store_true",
                     help="also one another session started")
    commands = top.add_subparsers(dest="command", required=True, metavar="command")

    def command(function, about, connects=True, acts=False):
        made = commands.add_parser(function.__name__, help=about, description=about)
        made.set_defaults(run_command=function, connects=connects, acts=acts)
        return made

    made = command(build, "build the game, once nothing else compiles", False)
    made.add_argument("--wait", type=float, default=300, help="seconds to wait for others")
    made.add_argument("--lines", type=int, default=30)
    made = command(start, "start a scratch game: cheap graphics, silent, zen mode", False)
    made.add_argument("name", nargs="?")
    made.add_argument("--tp", metavar="TARGET", help="where to go first")
    made.add_argument("--seed", type=int, default=3008233170)
    made.add_argument("--mode", default="zen", choices=["zen", "adventure", "survival"],
                      help="survival is the old name of adventure")
    made.add_argument("--set", action="append", default=[], metavar="SETTING=VALUE",
                      help="a line of settings.txt, such as shadows=high; also "
                           "player-input=true and focus-pause=true")
    made.add_argument("--save", help="a save file to continue instead")
    made.add_argument("--keep", action="store_true",
                      help="keep what the last game of this name saved, but its drive")
    made.add_argument("--binary", help="another build than target/quick/mrow")
    made.add_argument("--race", metavar="ID", help="start this race, such as ring-road")
    made.add_argument("--menu", action="store_true", help="stay in the main menu")
    made.add_argument("--wait", type=float, default=300, help="seconds to wait for another game to end")
    made.add_argument("--idle", type=int, default=15,
                      help="minutes unasked after which it closes itself; 0 for never")
    made.add_argument("--private", action="store_true", help="no queued tests of other sessions")
    command(games, "list the games running, and the tests queued in them", False)
    made = command(stop, "close the game, after the tests queued in it", False)
    made.add_argument("--now", action="store_true", help="without waiting for them")

    made = command(state, "print the state, or a part such as car.pos")
    made.add_argument("path", nargs="?")
    made = command(do, "run console lines, waiting for tp to arrive", acts=True)
    made.add_argument("line", nargs="+")
    made = command(call, "call any method; mrow.help lists them", acts=True)
    made.add_argument("method")
    made.add_argument("params", nargs="?", default="{}", help="JSON")
    made = command(near, "list entities near the car")
    made.add_argument("name", nargs="?", help="part of their name")
    made.add_argument("--radius", type=float, default=30)
    made.add_argument("--limit", type=int, default=20)
    made.add_argument("--components", action="store_true")
    made = command(shot, "save pictures: TARGET, TARGET@forward:up:yaw:pitch, or .@...", acts=True)
    made.add_argument("view", nargs="*")
    made.add_argument("--settle", type=float, help="seconds to wait before each")
    made.add_argument("--sheet", action="store_true", help="also all of them in one")
    made.add_argument("--width", type=int, default=800, help="of each in the sheet")
    made = command(perf, "measure frame times", acts=True)
    made.add_argument("seconds", nargs="?", type=float, default=5)
    made = command(log, "print errors and warnings from the game's log")
    made.add_argument("pattern", nargs="?", help="lines matching this instead")
    made.add_argument("--all", action="store_true")
    made.add_argument("--last", type=int, default=40)

    made = command(new, "copy a starter script, or list them", False)
    made.add_argument("starter", nargs="?")
    made.add_argument("file", nargs="?")
    made = command(run, "run a .rs, .wasm or .py script and report how it went", acts=True)
    made.add_argument("file")
    made.add_argument("arguments", nargs="*", help="for a .py script")
    made.add_argument("--timeout", type=float, default=120)
    made.add_argument("--ticks", type=float, default=10,
                      help="seconds update and fixed go on after run")
    made.add_argument("--keep", action="store_true", help="leave it running")
    made = command(queue, "run a script in any session's running game, when its turn comes", False)
    made.add_argument("file")
    made.add_argument("arguments", nargs="*", help="for a .py script")
    made.add_argument("--start", action="store_true", help="start a game if none runs")
    made.add_argument("--timeout", type=float, default=120)
    made.add_argument("--ticks", type=float, default=10,
                      help="seconds update and fixed go on after run")
    made = command(unload, "stop a script left running, or all", acts=True)
    made.add_argument("name", nargs="?")

    react_help = "run a console line on an event, such as hit=repair"
    made = command(listen, "print events as they happen, one JSON object a line")
    made.add_argument("--only", default="", metavar="KIND,KIND")
    made.add_argument("--until", metavar="KIND", help="end at the first of these")
    made.add_argument("--seconds", type=float, help="end after this long (code 3 with --until)")
    made.add_argument("--after", type=int, help="begin with the event of this number")
    made.add_argument("--on", action="append", default=[], dest="on_event",
                      metavar="KIND=LINE", help=react_help)
    made = command(dev, "dev server: reload scripts on save, and print events", acts=True)
    made.add_argument("file", nargs="*")
    made.add_argument("--assets", action="store_true", help="also reload changed assets")
    made.add_argument("--on", action="append", default=[], dest="on_event",
                      metavar="KIND=LINE", help=react_help)
    return top


def main():
    args = parser().parse_args()
    # Windows would write its own old encoding into a pipe.
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    try:
        if args.connects:
            args.on = mrow.connect(args.game, args.force)
            if args.command != "listen":
                mrow_queue.keep(args.on)
        if not args.acts:
            return args.run_command(args) or 0
        with mrow_queue.turn(args.on, args.command):
            try:
                return args.run_command(args) or 0
            finally:
                mrow_queue.keep(args.on)
    except (GameError, CompileError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    except KeyboardInterrupt:
        return 130


if __name__ == "__main__":
    sys.exit(main())
