# Python scripts

    from mrow_game import connect

    game = connect()                       # your session's game
    game.teleport("road")                  # waits until it is loaded
    game.do("hour 12")                     # raises GameError if refused
    game.drive(throttle=1, seconds=3)      # game time; waits for the end
    game.press("interact")                 # an action's key, as if by hand
    game.press("fire-main", 5)             # held for 5 seconds; does not wait
    game.drag([200, 700], [900, 300])      # with the mouse, in a window or menu
    print(game.car()["kmh"])
    box = game.spawn(shape="box", at=[0, 20, 0], body="dynamic")
    game.call("mrow.despawn", {"id": box})
    print(game.shot(".@-8:3:0:-8"))        # the picture's path
    for event in game.events(seconds=20):
        print(event)

Run it with `tools/mrow.py run FILE [ARGUMENTS]`, which finds `mrow_game` and
the game for it. `until(function, timeout, "what")` waits for anything else.
`mrow_game.start(...)` starts games from a script, such as one for each seed;
stop them in a `finally`.

What Python spawns stays until `mrow.despawn`.
