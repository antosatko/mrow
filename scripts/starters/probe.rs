//! Checks: go somewhere, do something, check what came of it.
use mrow::*;

mrow::script!(run);

fn run() {
    teleport("road");
    let before = car();
    log!(
        "at {:?}, {:.1} m above the ground",
        before.pos,
        before.above_ground
    );

    drive(1.0, 0.0);
    wait(3.0);
    let after = car();
    let_go();

    let went = distance(before.pos, after.pos);
    check!(went > 5.0, "went {went:.1} m in 3 s");
    check!(after.kmh > 10.0, "reached {:.0} km/h", after.kmh);
    check!(after.up[1] > 0.5, "still on its wheels");
}
