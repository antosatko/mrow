# Recipes

**Did my change break driving anywhere?**

    tools/mrow.py build && tools/mrow.py start
    tools/mrow.py run scripts/starters/tour.py road forest swamp climb tunnel

**Find a good number before writing it into Rust.** Read it in the code with
`tune("name", usual)` (gameplay/tuning.rs), build once, then compare values
with `do 'tune name 1.3'` and `shot`, or list them in `compare.py`.

**Does a Blender export look right?**

    tools/mrow.py run scripts/starters/model.py props/crate.glb 6

**What is this thing in front of the car?**

    tools/mrow.py near --radius 10 --components

**Reproduce a crash.** Write the steps as a Python script and leave
`tools/mrow.py listen --until exit` running: its last line has the exit code
and the errors before it. Recorded drives
([design/performance.md](../design/performance.md)) replay a player's.
