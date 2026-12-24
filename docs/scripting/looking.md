# Looking: pictures of the game

    tools/mrow.py shot                          # what the window shows now
    tools/mrow.py shot forest farm river        # go to each, one picture each
    tools/mrow.py shot 'park@-20:30:0:-25' '.@0:3:90:0'
    tools/mrow.py shot --sheet farm '.@-15:6:0:-15' '.@15:6:180:-15'

A view is `target@forward:up:yaw:pitch`. The target is anything `tp` takes, or
`.` to stay. The camera is that many metres forward of the car and up, turned
that many degrees left and up. `--sheet` puts all of them in one smaller
picture, which costs far less to look at; use it whenever detail is not the
point. The car is held still meanwhile. `--settle SECONDS` waits longer or
shorter before each (4 after going somewhere, else 1).

A camera anywhere, looking at a point:

    tools/mrow.py call mrow.camera '{"at": [10, 30, 5], "look": [0, 5, 0]}'
    tools/mrow.py shot
    tools/mrow.py call mrow.camera

(`shot` gives the camera back when it ends, so set it again before each.)
