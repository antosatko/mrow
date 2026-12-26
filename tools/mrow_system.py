"""What differs between Linux and Windows for `mrow_game.py`: locks, which
programs run, free memory, and starting and ending the game.

Run as a program (`mrow_system.py EXIT_FILE LIMIT BINARY`) it is what looks
after the game on Windows: it waits for it, notes how it ended, and ends it
if it takes too much memory. On Linux `sh` and `systemd-run` do that.
"""

import contextlib
import csv
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import time

WINDOWS = os.name == "nt"

if WINDOWS:
    import ctypes
    import msvcrt
    from ctypes import wintypes

    KERNEL = ctypes.WinDLL("kernel32", use_last_error=True)
    KERNEL.OpenProcess.restype = wintypes.HANDLE
    KERNEL.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    KERNEL.CloseHandle.argtypes = [wintypes.HANDLE]
    KERNEL.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    KERNEL.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    # May be waited for, and may be asked about.
    ACCESS = 0x00100000 | 0x1000
    WAIT_TIMEOUT = 0x102

    class MemoryStatus(ctypes.Structure):
        _fields_ = [("length", wintypes.DWORD), ("load", wintypes.DWORD),
                    *((name, ctypes.c_ulonglong) for name in (
                        "total", "free", "total_page", "free_page",
                        "total_virtual", "free_virtual", "extended"))]

    class MemoryCounters(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("faults", wintypes.DWORD),
                    *((name, ctypes.c_size_t) for name in (
                        "peak", "used", "a", "b", "c", "d", "e", "f"))]

    KERNEL.K32GetProcessMemoryInfo.argtypes = [
        wintypes.HANDLE, ctypes.POINTER(MemoryCounters), wintypes.DWORD]
    # The same for every checkout and session of this user.
    ONE_GAME = pathlib.Path.home() / ".mrow-start.lock"
else:
    import fcntl

    ONE_GAME = (pathlib.Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp"))
                / f"mrow-start-{os.getuid()}")


# ---------------------------------------------------------------- locks

def try_lock(file):
    """Takes the lock on an open file, or says that another has it. It goes
    when the file is closed or its holder dies."""
    try:
        if WINDOWS:
            file.seek(0)
            msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        return False
    return True


def unlock(file):
    if WINDOWS:
        file.seek(0)
        msvcrt.locking(file.fileno(), msvcrt.LK_UNLCK, 1)
    else:
        fcntl.flock(file, fcntl.LOCK_UN)


@contextlib.contextmanager
def locked(path):
    """Holds the lock on the file at `path`, waiting for it."""
    with open(path, "w") as file:
        while not try_lock(file):
            time.sleep(0.05)
        try:
            yield
        finally:
            unlock(file)


# ------------------------------------------------------------- programs

def memory_free():
    """Megabytes, or None where that cannot be read."""
    if WINDOWS:
        status = MemoryStatus(length=ctypes.sizeof(MemoryStatus))
        if KERNEL.GlobalMemoryStatusEx(ctypes.byref(status)):
            return status.free >> 20
        return None
    with contextlib.suppress(OSError):
        for line in open("/proc/meminfo"):
            if line.startswith("MemAvailable"):
                return int(line.split()[1]) // 1024
    return None


def any_running(name):
    """Whether a program called `name` runs. On Windows also `name-old` and
    the like: a running game is renamed to make room for a new build."""
    if WINDOWS:
        listed = subprocess.run(["tasklist", "/FO", "CSV", "/NH"], capture_output=True,
                                text=True, errors="replace").stdout
        names = [row[0].lower() for row in csv.reader(listed.splitlines()) if row]
        return any(found == f"{name}.exe"
                   or found.startswith(f"{name}-") and found.endswith(".exe")
                   for found in names)
    states = subprocess.run(["ps", "-C", name, "-o", "stat="],
                            capture_output=True, text=True).stdout.split()
    return any(not state.startswith("Z") for state in states)


def born(pid):
    """When the process began, in the system's own count, which tells it from
    a later one with the same number; None if it has ended."""
    if not WINDOWS:
        return 0 if os.path.exists(f"/proc/{pid}") else None
    handle = KERNEL.OpenProcess(ACCESS, False, pid)
    if not handle:
        return None
    try:
        if KERNEL.WaitForSingleObject(handle, 0) != WAIT_TIMEOUT:
            return None
        times = [wintypes.FILETIME() for _ in range(4)]
        if not KERNEL.GetProcessTimes(handle, *map(ctypes.byref, times)):
            return None
        return times[0].dwHighDateTime << 32 | times[0].dwLowDateTime
    finally:
        KERNEL.CloseHandle(handle)


def running(record):
    """Whether a game's process lives, and is still that game."""
    if WINDOWS:
        began = born(record["pid"])
        return began is not None and began == record.get("born")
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


# ------------------------------------------------------------- the game

def launch(binary, ended, limit, **options):
    """Starts the game apart from this program. How it ended is written to
    `ended`; past `limit` megabytes it is stopped rather than someone's work."""
    if WINDOWS:
        command = [sys.executable, __file__, str(ended), str(limit), str(binary)]
        flags = subprocess.CREATE_NEW_PROCESS_GROUP | subprocess.CREATE_NO_WINDOW
        return subprocess.Popen(command, creationflags=flags, **options)
    command = ["sh", "-c", '"$1"; echo $? > "$2"', "sh", str(binary), str(ended)]
    if shutil.which("systemd-run"):
        command = ["systemd-run", "--user", "--scope", "-q", "-p",
                   f"MemoryMax={limit}M", *command]
    return subprocess.Popen(command, start_new_session=True, **options)


def end(pid, force):
    """Ends a game started with `launch`, and all it started."""
    if WINDOWS:
        # Windows can only ask windows to close, which `mrow.quit` did.
        if force:
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(pid)], capture_output=True)
        return
    with contextlib.suppress(ProcessLookupError):
        os.killpg(pid, signal.SIGKILL if force else signal.SIGTERM)


def make_room(binary):
    """Windows cannot replace a program that runs, but can rename it: moves
    such a one aside for a new build. Returns where to, if it did."""
    if not WINDOWS or not binary.exists():
        return None
    for old in binary.parent.glob(f"{binary.stem}-aside-*.exe"):
        with contextlib.suppress(OSError):
            old.unlink()
    try:
        with open(binary, "r+b"):
            return None
    except PermissionError:
        aside = binary.with_name(f"{binary.stem}-aside-{int(time.time())}.exe")
        return binary.rename(aside)


def polite(command):
    """The command and options that run it behind other programs."""
    if WINDOWS:
        return command, {"creationflags": subprocess.BELOW_NORMAL_PRIORITY_CLASS}
    return ["nice", *command], {}


def look_after(ended, limit, binary):
    game = subprocess.Popen([binary])
    counters = MemoryCounters(size=ctypes.sizeof(MemoryCounters))
    while True:
        with contextlib.suppress(subprocess.TimeoutExpired):
            code = game.wait(timeout=1)
            break
        KERNEL.K32GetProcessMemoryInfo(int(game._handle), ctypes.byref(counters), counters.size)
        if counters.used >> 20 > int(limit):
            game.kill()
            code = f"it took more than {limit} MB"
            break
    pathlib.Path(ended).write_text(str(code))


if __name__ == "__main__":
    look_after(*sys.argv[1:])
