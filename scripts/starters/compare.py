"""Compare looks: the same view with a `tune` number, hour or weather varied."""

from mrow_game import connect

VIEW = "road@-8:3:0:-8"
# Console lines to run before each picture.
VARIANTS = {
    "noon": ["hour 12", "weather clear"],
    "evening": ["hour 19", "weather clear"],
    "rain": ["hour 12", "weather rain"],
}

game = connect()
target, _, camera = VIEW.partition("@")
game.teleport(target)
game.call("mrow.hold", {"on": True})
try:
    for name, lines in VARIANTS.items():
        for line in lines:
            game.do(line)
        path = game.shot(f".@{camera}", game.shots / f"{name}.png", settle=4)
        frames = game.frames(2)
        print(f"{path}  median frame {frames['median']} ms, p99 {frames['p99']} ms")
finally:
    for line in ("hour auto", "weather auto"):
        game.do(line)
    game.call("mrow.camera")
    game.call("mrow.hold", {"on": False})
