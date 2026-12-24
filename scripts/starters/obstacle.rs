//! Collision: put boxes in the car's way and see what a crash does.
use mrow::*;

mrow::script!(run);

fn run() {
    teleport("road");
    let start = car();
    // A wall of loose boxes 25 m ahead, standing on the ground.
    let middle = along(start.pos, start.forward, 25.0);
    let right = [-start.forward[2], 0.0, start.forward[0]];
    for i in 0..5 {
        let at = along(middle, right, (i as f32 - 2.0) * 1.2);
        let ground = height(at[0], at[2]);
        for level in 0..2 {
            let y = ground + 0.55 + level as f32 * 1.05;
            spawn_box([at[0], y, at[2]], [1.0, 1.0, 1.0], "dynamic");
        }
    }
    wait(1.0);

    command("speed 80");
    let mut slowest = f32::MAX;
    for _ in 0..30 {
        wait(0.1);
        slowest = slowest.min(car().kmh);
    }
    let end = car();
    log!(
        "slowed to {slowest:.0} km/h, durability {:.2}",
        end.durability
    );
    check!(slowest < 75.0, "the boxes slowed the car");
    check!(end.up[1] > 0.3, "the car did not turn over");
}
