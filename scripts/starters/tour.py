"""Many places: visit each, note what is wrong there and what it costs."""

import sys

from mrow_game import GameError, connect

PLACES = sys.argv[1:] or ["road", "forest", "farm", "river", "market"]

game = connect()
failed = 0
for place in PLACES:
    try:
        game.teleport(place)
        errors = len(game.log(r" ERROR ", 10_000))
        game.do("speed 40")
        frames = game.frames(3)
        car = game.car()
        errors = len(game.log(r" ERROR ", 10_000)) - errors
        fell = car["above_ground"] < -2
        failed += fell or errors > 0
        print(f"{place:12} {'FELL' if fell else 'ok':5} {errors} errors, "
              f"median {frames['median']} ms, worst {frames['worst']} ms, {car['biome']}")
    except GameError as error:
        failed += 1
        print(f"{place:12} {error}")
sys.exit(failed > 0)
