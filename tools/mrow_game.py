"""Scripting a running Mrow from Python: starting a scratch game, asking it
things, pictures, events, and compiling WebAssembly scripts for it.

    from mrow_game import connect
    game = connect()            # the game `tools/mrow.py start` started
    game.teleport("road")
    game.drive(throttle=1, seconds=5)

`tools/mrow.py` is the same on the command line. Manual: docs/scripting/python.md.
Standard library only.
"""

import contextlib
import fcntl
import hashlib
import http.client
import json
import os
import pathlib
import queue
import re
import shutil
import signal
import socket
import subprocess
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
PLAY = ROOT / "target" / "mrow-play"
SDK = ROOT / "scripts" / "sdk"
BINARY = ROOT / "target" / "quick" / "mrow"
# Whose games these are: one agent session does not touch another's.
OWNER = os.environ.get("CLAUDE_CODE_SESSION_ID", "")
# Megabytes that must be free before a game starts (it takes some 4500 with
# what the graphics hold), and the most it may use itself.
NEEDED, LIMIT = 5000, 10000
# A game that leaves less than so many megabytes while it loads is given up.
SPARE = 400
# Held while a game starts, by every checkout on this machine.
ONE_GAME = pathlib.Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / f"mrow-start-{os.getuid()}"

# The lowest graphics, every feature off, silent and windowed. Reflections
# cannot be off: the game would ignore that and take its default.
SETTINGS = {
    "version": "1", "ui-scale": "1", "camera-distance": "7", "volume": "0",
    "show-hud": "false", "antialiasing": "off", "ambient-occlusion": "off",
    "shadows": "off", "bloom": "false", "view-distance": "3", "grass": "false",
    "grass-distance": "50", "grass-density": "10", "grass-shadows": "false",
    "reflections": "low", "cinematic": "false", "raindrops": "false",
    "sharpening": "0", "motion-blur": "0", "render-scale": "50",
    "field-of-view": "62", "fullscreen": "false", "vsync": "false",
    "brightness": "100", "gamma": "100", "contrast": "100", "saturation": "100",
    "camera-follow": "true", "aim-toggle": "false",
    "speed-unit": "kmh", "pronouns": "they",
}
# The file of the save that `mrow.play` continues.
AUTOSAVE = "quicksave.txt"
SAVE = """version 8
seed {seed}
pos 0 5 0
yaw 0
odometer 0
vehicle truck 10 10 10 10 10 10 10
durability 1
mode {mode}
threat normal
turret 0 machine-gun
utility float-ring
scrap 0
weather 60 0
"""

COLOURS = re.compile(r"\x1b\[[0-9;]*m")
TROUBLE = re.compile(r" ERROR |panicked at|^thread .* panicked|^error:|SIG[A-Z]+")


class GameError(Exception):
    """The game refused, is gone, or took too long."""


def memory_free():
    """Megabytes, or None where that cannot be read."""
    with contextlib.suppress(OSError):
        for line in open("/proc/meminfo"):
            if line.startswith("MemAvailable"):
                return int(line.split()[1]) // 1024
    return None


# ---------------------------------------------------------------- games

def no_room():
    """Why a game should not start now, if it should not."""
    free = memory_free()
    if free is not None and free < NEEDED:
        return (f"only {free} MB of memory free, {NEEDED} needed: "
                "other programs are using it")
    states = subprocess.run(["ps", "-C", "mrow", "-o", "stat="],
                            capture_output=True, text=True).stdout.split()
    if any(not state.startswith("Z") for state in states):
        return "a game is running already, and only one may run at a time"
    return None


def sources():
    """The commit checked out, and whether files differ from it."""
    done = subprocess.run(["git", "describe", "--always", "--dirty"], cwd=ROOT,
                          capture_output=True, text=True)
    return done.stdout.strip() or "unknown"


def games():
    """Every game known here, running or not, as its record."""
    found = []
    for file in sorted(PLAY.glob("*/game.json")):
        with contextlib.suppress(ValueError, OSError):
            found.append(json.loads(file.read_text()))
    return found


def running(record):
    """Whether its process lives, and is still that game."""
    process = pathlib.Path(f"/proc/{record['pid']}")
    try:
        while not (command := (process / "cmdline").read_bytes()):
            # Empty once it has ended, but also for a moment while it launches,
            # when one program replaces another.
            if (process / "stat").read_text().rpartition(")")[2].split()[0] in "ZX":
                return False
            time.sleep(0.001)
    except OSError:
        return False
    return record["folder"].encode() in command


def connect(name=None, force=False):
    """The game called `name`, else the one `MROW_GAME` names, else the
    newest of this session."""
    name = name or os.environ.get("MROW_GAME")
    alive = [game for game in games() if running(game)]
    if name:
        chosen = [game for game in alive if game["name"] == name]
    else:
        chosen = [game for game in alive if game["owner"] == OWNER]
    if not chosen:
        others = ", ".join(game["name"] for game in alive) or "none"
        raise GameError(f"no such game is running (running: {others}); "
                        "start one with: tools/mrow.py start")
    game = max(chosen, key=lambda game: game["started"])
    # A queued test may use the game while it is its turn.
    if game["owner"] != OWNER and not force and os.environ.get("MROW_TURN") != game["name"]:
        raise GameError(f"{game['name']} belongs to another session; "
                        "queue tests in it (tools/mrow.py queue FILE) or start your own")
    return Game(game)


def start(*arguments, wait=300, **named):
    """Starts a game as `_start` does, once no other runs on this machine and
    there is memory for it; `wait` is how many seconds to wait for that."""
    until = time.time() + wait
    with open(ONE_GAME, "w") as lock:
        while True:
            problem = "another game is starting"
            with contextlib.suppress(BlockingIOError):
                fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                problem = no_room()
                if not problem:
                    # Held until the game is up and seen by everybody.
                    return _start(*arguments, **named)
                fcntl.flock(lock, fcntl.LOCK_UN)
            if time.time() > until:
                raise GameError(f"{problem}; queue the test in it (tools/mrow.py "
                                "queue FILE) or try again later")
            time.sleep(2)


def _start(name=None, seed=3008233170, mode="zen", binary=None, settings=None,
          save=None, idle=900, play=True, private=False, keep=False):
    """Starts a game with scratch data and waits until it can be played. `keep`
    leaves what the last game of this name saved, except its settings."""
    binary = pathlib.Path(binary or BINARY).resolve()
    if not binary.exists():
        raise GameError(f"{binary} is not built: tools/mrow.py build")
    unknown = set(settings or {}) - set(SETTINGS)
    if unknown:
        raise GameError(f"no setting {', '.join(unknown)}; there are {', '.join(SETTINGS)}")
    name = name or f"game-{os.getpid()}"
    if not re.fullmatch(r"[\w-]+", name) or name in ("wasm", "sdk"):
        raise GameError("a name may only have letters, digits, - and _")
    folder = PLAY / name
    if any(game["name"] == name and running(game) for game in games()):
        raise GameError(f"{name} is already running")
    if not keep:
        shutil.rmtree(folder / "data", ignore_errors=True)
    (folder / "data" / "saves").mkdir(parents=True, exist_ok=True)
    chosen = SETTINGS | (settings or {})
    (folder / "data" / "settings.txt").write_text(
        "".join(f"{key}={value}\n" for key, value in chosen.items()))
    text = pathlib.Path(save).read_text() if save else SAVE.format(seed=seed, mode=mode)
    (folder / "data" / "saves" / AUTOSAVE).write_text(text)

    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    # What the last game of this name left for those taking turns.
    for left in ("kept", "closing"):
        (folder / left).unlink(missing_ok=True)
    shutil.rmtree(folder / "queue", ignore_errors=True)
    # The shell notes how the game ended, for `events` and `died`.
    ended = folder / "exit"
    ended.unlink(missing_ok=True)
    command = ["sh", "-c", '"$1"; echo $? > "$2"', "sh", str(binary), str(ended)]
    if shutil.which("systemd-run"):
        # Short of memory, this game is stopped rather than someone's work.
        command = ["systemd-run", "--user", "--scope", "-q", "-p",
                   f"MemoryMax={LIMIT}M", *command]
    environment = os.environ | {
        "MROW_DATA": str(folder / "data"), "MROW_PORT": str(port),
        "MROW_IDLE_QUIT": str(idle), "BEVY_ASSET_ROOT": str(ROOT),
    }
    for variable in ("MROW_SHOTS", "MROW_ORDERS", "MROW_REPLAY"):
        environment.pop(variable, None)
    with open(folder / "log.txt", "w") as log:
        process = subprocess.Popen(command, cwd=ROOT, env=environment, stdout=log,
                                   stderr=log, stdin=subprocess.DEVNULL,
                                   start_new_session=True)
    built = time.localtime(binary.stat().st_mtime)
    record = {"name": name, "pid": process.pid, "port": port, "owner": OWNER,
              "folder": str(folder), "binary": str(binary), "started": time.time(),
              "private": private,
              "sources": f"{sources()}, built {time.strftime('%d %b %H:%M', built)}"}
    (folder / "game.json").write_text(json.dumps(record))
    game = Game(record)
    try:
        game.watch_memory = True
        # Someone at the keyboard may have pressed Continue already.
        begun = ("MainMenu", "Loading", "InGame")
        app = game.until(lambda: (app := game.state()["app"]) in begun and app,
                         90, "the main menu")
        if play:
            if app == "MainMenu":
                game.call("mrow.play")
            game.wait_ready(180)
            # A save the game cannot read gives a new world in Survival, where
            # raiders would spoil whatever is tried.
            wanted = re.search(r"^seed (\d+)$", text, re.M)
            if wanted and game.state()["seed"] != int(wanted[1]):
                raise GameError("the game did not take the save: "
                                + "; ".join(game.log("save", 3)))
        game.watch_memory = False
    except BaseException:
        game.stop()
        raise
    return game


class Game:
    """A running game."""

    def __init__(self, record):
        self.name = record["name"]
        self.record = record
        self.port = record["port"]
        self.folder = pathlib.Path(record["folder"])
        self.watch_memory = False
        self.shots = pathlib.Path(os.environ.get("MROW_SHOT_FOLDER", self.folder / "shots"))

    # -- asking

    def call(self, method, params=None, timeout=60):
        """Any method; `call("mrow.help")` lists the game's own, and Bevy's
        `world.query` and the rest work too."""
        question = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method,
                               "params": params or {}})
        link = http.client.HTTPConnection("127.0.0.1", self.port, timeout=timeout)
        try:
            link.request("POST", "/", question, {"Content-Type": "application/json"})
            answer = json.loads(link.getresponse().read())
        except (OSError, http.client.HTTPException) as error:
            if not running(self.record):
                raise GameError(self.died()) from None
            raise GameError(f"{method}: no answer ({error!r})") from None
        finally:
            link.close()
        if "error" in answer:
            raise GameError(f"{method}: {answer['error']['message']}")
        return answer.get("result")

    def state(self):
        return self.call("mrow.state")

    def car(self):
        return self.state()["car"]

    def do(self, line):
        """Runs a console line; raises if it did not work."""
        answer = self.call("mrow.do", {"line": line})
        if not answer["ok"]:
            raise GameError(f"{line}: {answer['outcome']}")
        return answer.get("outcome", "")

    def until(self, holds, timeout=60, what="that"):
        """Waits until `holds()` is true and returns it."""
        end = time.time() + timeout
        short = 0
        while True:
            problem = None
            if self.watch_memory:
                free = memory_free()
                short = short + 1 if free is not None and free < SPARE else 0
                if short > 20:
                    raise GameError("memory ran short while loading, so the game "
                                    "was closed; try again later")
            try:
                if value := holds():
                    return value
            except GameError as error:
                problem = error
            if not running(self.record):
                raise GameError(self.died())
            if time.time() > end:
                raise GameError(f"waited {timeout} s for {what}"
                                + (f" ({problem})" if problem else ""))
            time.sleep(0.1)

    def wait_ready(self, timeout=120):
        """Until the car stands on loaded land."""
        self.until(lambda: self.state()["ready"], timeout, "the land to load")

    # -- acting

    def restart(self):
        """Loads the save again: the world as after `start`, with nothing
        left of what was tried."""
        self.call("mrow.play")
        self.until(lambda: self.state()["app"] != "InGame", 10, "loading to begin")
        self.wait_ready(180)

    def teleport(self, target, timeout=120):
        """To a console target (`road`), or `"120 -340"`."""
        self.do(f"&tp {target}")
        self.wait_ready(timeout)
        last = self.call("mrow.log")["entries"][-1]
        if not last["ok"]:
            raise GameError(f"tp {target}: {last['outcome']}")
        return last["outcome"]

    def drive(self, seconds=None, **controls):
        """`throttle`, `brake`, `steer` and `handbrake` for that many seconds
        of game time, waiting for the end; without `seconds`, until told
        otherwise. No arguments let go."""
        if seconds is None:
            return self.call("mrow.drive", controls)
        end = self.state()["seconds"] + seconds
        self.call("mrow.drive", controls | {"seconds": seconds})
        self.until(lambda: self.state()["seconds"] >= end, seconds * 10 + 10, "the drive")

    def press(self, action, seconds=0.12):
        """The key of `interact`, `fire-main` and so on, down that long."""
        return self.call("mrow.press", {"action": action, "seconds": seconds})

    def mouse(self, at, button=None, wheel=0):
        """The pointer to `at` in the window, in logical pixels, and `press`
        or `release` of the left button there, or that many lines of the
        wheel, down being negative."""
        what = {"at": list(at)} | ({"button": button} if button else {})
        return self.call("mrow.mouse", what | ({"wheel": wheel} if wheel else {}))

    def drag(self, start, end, steps=8, drop=True):
        """What is at `start` to `end` with the mouse, and dropped there."""
        self.mouse(start)
        self.mouse(start)  # the interface finds what is under it a frame later
        self.mouse(start, "press")
        for step in range(1, steps + 1):
            self.mouse([a + (b - a) * step / steps for a, b in zip(start, end)])
        self.mouse(end)
        if drop:
            self.mouse(end, "release")

    def spawn(self, **what):
        return self.call("mrow.spawn", what)["id"]

    def near(self, **what):
        return self.call("mrow.near", what)["entities"]

    def ground(self, x, z):
        return self.call("mrow.ground", {"x": x, "z": z})

    def shot(self, view=".", path=None, settle=None):
        """Takes a picture and returns its path. `view` is `target`,
        `target@forward:up:yaw:pitch`, or `.` for the target to stay."""
        target, _, offset = view.partition("@")
        if offset:
            numbers = [float(number) for number in offset.split(":")]
            if len(numbers) != 4:
                raise GameError(f"{view}: a camera is @forward:up:yaw:pitch")
            self.call("mrow.camera", {"offset": numbers})
        if target != ".":
            self.teleport(target)
        time.sleep(settle if settle is not None else (1 if target == "." else 4))
        if path is None:
            name = re.sub(r"\W+", "_", target).strip("_") or "here"
            path = self.shots / f"{int(time.time() * 1000)}-{name}.png"
        path = pathlib.Path(path).resolve()
        path.unlink(missing_ok=True)
        self.call("mrow.shot", {"path": str(path)})
        # A PNG ends with this chunk, so it is whole once that is there.
        self.until(lambda: path.exists() and path.read_bytes()[-8:-4] == b"IEND",
                   30, "the picture")
        return path

    def frames(self, seconds=5):
        """Frame times in milliseconds over that long."""
        self.call("mrow.frames", {"reset": True})
        time.sleep(seconds)
        return self.call("mrow.frames")

    # -- events

    def events(self, seconds=None, log=True, after=None):
        """Yields what happens, as it does, until the game closes or for
        that many seconds: the
        game's events, and with `log` errors from its log file. `after` is
        the number of the first event wanted, for some of the past."""
        found = queue.Queue()
        end = time.time() + seconds if seconds else float("inf")
        over = threading.Event()
        if after is None:
            after = self.call("mrow.events", {"after": 1 << 60})["next"]
        threading.Thread(target=self._stream, args=(found, over, after), daemon=True).start()
        if log:
            threading.Thread(target=self._trouble, args=(found, over), daemon=True).start()
        try:
            while True:
                left = end - time.time()
                if left <= 0:
                    return
                try:
                    yield found.get(timeout=min(left, 0.5))
                except queue.Empty:
                    if not running(self.record):
                        yield {"event": "exit", "how": self.died()}
                        return
        finally:
            over.set()

    def _stream(self, found, over, after):
        question = json.dumps({"jsonrpc": "2.0", "id": 1,
                               "method": "mrow.events+watch", "params": {}})
        while not over.is_set() and running(self.record):
            link = http.client.HTTPConnection("127.0.0.1", self.port, timeout=2)
            try:
                link.request("POST", "/", question)
                stream = link.getresponse()
                # What came before the stream was open, or while it was cut.
                batch = self.call("mrow.events", {"after": after})["events"]
                while not over.is_set():
                    for event in batch:
                        if event["n"] >= after:
                            after = event["n"] + 1
                            found.put(event)
                    line = stream.readline()
                    if not line:
                        break
                    batch = []
                    if line.startswith(b"data:"):
                        batch = json.loads(line[5:]).get("result") or []
            except (OSError, ValueError, http.client.HTTPException, GameError):
                # Quiet for a while, or closed: open it again.
                over.wait(0.05)
            finally:
                link.close()

    def _trouble(self, found, over):
        with open(self.folder / "log.txt", errors="replace") as log:
            log.seek(0, os.SEEK_END)
            while not over.is_set():
                line = log.readline()
                if not line:
                    over.wait(0.1)
                elif (TROUBLE.search(line := COLOURS.sub("", line).strip())
                      # Scripts tell of their own troubles as events.
                      and " mrow_script::wasm: " not in line):
                    found.put({"event": "error", "text": line[:500]})

    # -- the log, and the end

    def log(self, pattern=None, last=40):
        lines = COLOURS.sub("", (self.folder / "log.txt").read_text(errors="replace"))
        lines = [line for line in lines.splitlines()
                 if pattern is None or re.search(pattern, line)]
        return lines[-last:]

    def died(self):
        """How the game ended, with the last errors from its log."""
        try:
            code = (self.folder / "exit").read_text().strip()
        except OSError:
            code = "unknown: it was killed"
        trouble = self.log(TROUBLE.pattern, 8) if code != "0" else []
        return "\n".join([f"the game closed (exit code {code})", *trouble])

    def stop(self):
        """Closes it, by force if it does not."""
        with contextlib.suppress(GameError):
            self.call("mrow.quit", timeout=5)
        for wait, kind in ((8, signal.SIGTERM), (3, signal.SIGKILL)):
            end = time.time() + wait
            while running(self.record) and time.time() < end:
                time.sleep(0.1)
            if running(self.record):
                with contextlib.suppress(ProcessLookupError):
                    os.killpg(self.record["pid"], kind)

    # -- WebAssembly scripts

    def load(self, script, name=None):
        """Compiles a `.rs` script if need be and starts it; its name."""
        script = pathlib.Path(script)
        code = compile_script(script) if script.suffix == ".rs" else script.resolve()
        params = {"path": str(code), "name": name or script.stem}
        return self.call("mrow.script.load", params)["name"]

    def script(self, name, after=0):
        found = self.call("mrow.script.list", {"name": name, "after": after})
        if not found:
            raise GameError(f"no script {name}")
        return found[0]


# ------------------------------------------------------ compiling scripts

class CompileError(Exception):
    pass


def _rustc(arguments):
    done = subprocess.run(["rustc", "--edition", "2024", *map(str, arguments)],
                          cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        raise CompileError(done.stderr.strip())
    return done.stderr.strip()


def _wasm_target():
    """The installed WebAssembly target, its library folder, and how to link
    a plain module for it."""
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT,
                             capture_output=True, text=True, check=True).stdout.strip()
    rustlib = pathlib.Path(sysroot) / "lib" / "rustlib"
    for target in ("wasm32-unknown-unknown", "wasm32-wasip1", "wasm32-wasip2"):
        if (rustlib / target / "lib").exists():
            linker = []
            if target != "wasm32-unknown-unknown":
                # The usual linker for these wraps the module into a
                # component, which the game does not take.
                lld = next(rustlib.glob("*/bin/rust-lld"))
                linker = ["-C", f"linker={lld}", "-C", "linker-flavor=wasm-ld"]
            return target, sysroot, linker
    raise CompileError("no WebAssembly target is installed: "
                       "rustup target add wasm32-unknown-unknown")


def compile_script(script):
    """Compiles a script for the game and returns the module's path. What is
    already compiled is used again."""
    script = pathlib.Path(script).resolve()
    if not script.exists():
        raise CompileError(f"{script} is not there")
    out = PLAY / "wasm"
    out.mkdir(parents=True, exist_ok=True)
    target, sysroot, linker = _wasm_target()
    options = ["--target", target, "-O", "-C", "panic=abort"]
    sources = b"".join(file.read_bytes() for file in sorted(SDK.glob("*.rs")))
    stamp = hashlib.sha1(sources + sysroot.encode() + target.encode()).hexdigest()[:12]
    library = out / f"sdk-{stamp}" / "libmrow.rlib"
    with open(out / "lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not library.exists():
            library.parent.mkdir(exist_ok=True)
            _rustc([SDK / "mrow.rs", "--crate-name", "mrow", "--crate-type", "rlib",
                    *options, "-o", library])
    code = script.read_bytes()
    stamp = hashlib.sha1(code + str(library).encode() + str(script).encode()).hexdigest()[:12]
    module = out / f"{script.stem}-{stamp}.wasm"
    # A script split into files with `mod` is compiled every time.
    if not module.exists() or re.search(rb"^\s*(pub )?mod \w+;|include", code, re.M):
        partial = module.with_suffix(f".{os.getpid()}")
        said = _rustc([script, "--crate-name", re.sub(r"\W", "_", script.stem),
                       "--crate-type", "cdylib", *options, *linker,
                       "-C", "strip=debuginfo", "--extern", f"mrow={library}",
                       "-o", partial])
        partial.rename(module)
        if said:
            print(said)
    return module
