# Deliveries (`gameplay/deliveries.rs`)

In Adventure every farm, warehouse and town has one job at a time: cargo for
another such place at least `FAR` metres off. `ask_for_work` finds the nearest
one along the roads on the async pool (`RoadMap::way`) as the car comes to a
place, so the job, its length and its pay are known before the shop window
offers it, and the guide has its way at once. The place and the number of jobs
taken so far pick the cargo and the distance, so each job differs.

The shop window shows the job as a row above the wares (`JOB_ROW` in
`ui/shop.rs`) and asks through `JobRequest`. One job is done at a time;
leaving the cargo behind works in any shop.

`Haul::whole` is the share of the cargo left. `suffer` takes every `CarHit`
off it by the cargo's `frailty`, but none behind a shield:

- **Glass** breaks with crashes and hard landings.
- **Machinery** hardly breaks, but takes engine force
  (`Deliveries::engine_share`, read by `car/physics.rs`).
- **Fuel** pays best, brings two ambushes, and blows up when shot at too
  often.

`ambush` orders raiders (`EnemyOrders::spawn`) at set shares of the way.
Reaching the place delivers, and pays by what is whole. The guide's
`Goal::Delivery` leads there and comes first when the player cycles the guide.

`Deliveries` is saved as a `jobs` line, and a `haul` line while there is cargo
on board.
