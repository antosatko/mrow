# Asking and doing

    tools/mrow.py state                    # everything
    tools/mrow.py state car.pos            # a part of it
    tools/mrow.py do 'hour 19' 'weather storm' 'speed 90'
    tools/mrow.py do 'tp rivercity'        # comes back once it is loaded
    tools/mrow.py do 'car buggy'           # swaps the car driven
    tools/mrow.py do 'tune'                # the renderer's numbers to try
    tools/mrow.py near crate --radius 50 --components
    tools/mrow.py perf 5                   # frame times over 5 s, and the graphics card's passes
    tools/mrow.py call mrow.memory '{"limit": 10}'  # what takes memory, in MB
    tools/mrow.py log                      # errors and warnings only

`do` runs the console's own commands; `do help` lists them, and the console in
the game explains each. A line that did not work ends with code 2.

`call` reaches every method, with JSON:

    tools/mrow.py call mrow.help           # all of them, with parameters
    tools/mrow.py call mrow.ground '{"x": 100, "z": -40}'
    tools/mrow.py call mrow.drive '{"throttle": 1, "steer": 0.2, "seconds": 3}'
    tools/mrow.py call mrow.menu '{"key": "tab"}'     # walk a menu or window
    tools/mrow.py call mrow.focus                     # what has focus, what can
    tools/mrow.py call mrow.pad '{"button": "rb"}'    # a controller, with
                                                      # --set player-input=true
    tools/mrow.py call mrow.mouse '{"at": [640, 360], "button": "press"}'
    tools/mrow.py call mrow.spawn '{"shape": "box", "at": [0, 20, 0], "body": "dynamic"}'

Positions are metres, `[east, up, south]`; angles are degrees; speeds are m/s
unless called `kmh`.

Bevy's own remote methods work too, for components and resources with
reflection, such as `Transform` and `Name` but not most of the game's own:

    tools/mrow.py call world.query '{"data": {"components": ["bevy_transform::components::transform::Transform"]}, "filter": {"with": ["bevy_camera::components::Camera3d"]}}'

To make a game type visible there, derive `Reflect` with
`#[reflect(Component)]` or `#[reflect(Resource)]` and register it.
