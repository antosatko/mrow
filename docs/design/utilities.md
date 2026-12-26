# Utilities, scrap and shops

## Utilities (`gameplay/utilities.rs`)

A car carries one utility at the front, one at the sides and one on its back
(`UtilitySlot`). What stands on the hood is a front one; what hangs on the
flanks or goes round the car is a side one, so the slots never collide. `Utility` is the catalogue: each has a slot, a stable key
(strings, saves, console) and an `Activation`: passive, held, held until it
runs dry (`Burn`), switched on and off, pressed with a few uses, or timed.
To add one, add a variant, its slot and activation, its effect, its parts in
`utilities/model/shapes.rs` and `utilities/model/files.rs`, its name key in `ui/garage.rs` and its strings.

A utility is drawn from `assets/utilities/<key>.glb`, built by
`tools/blender_gadgets.py`, or from primitives without the file. Flames and
the shield's bubble are always primitives. `Mounts` says where they go: on
the hood, and in the middle of the tail's face. A whole model's come from its
`VehicleSpec`, a car of parts has them from its parts, and what is fitted is
built anew when they change.

`Utilities` (saved) is what the player owns and has fitted. All owned ones
are kept, and fitted or taken off in the vehicle designer (`SlotRequests`). A new run
starts with the one picked in the garage (`StarterUtility`); zen drives own
all but the weapons among them, and a race brings its own.

`read_utility_controls` collects held keys and presses in `Update`
(`UseFront`, Left Shift; `UseSide`, Q; `UseBack`, right mouse or G). `run_slots` then
runs each slot's charge in the fixed step, before `DrivePhysics`, into
`UtilitySlots`. Everything else asks `UtilitySlots::working`, or reads the
`UtilityUsed` message for one press. A utility swapped in starts empty, and
an empty slot keeps the charge of what was in it, so swapping does not
recharge.

| Effect | Where |
| --- | --- |
| Rocket boost and burst, springs, suction, glider, gyro, propeller | `utilities/physics.rs` |
| Mines, shock pulse, ram plate, point defense | `weapons/gadgets.rs` |
| Shield (no `CarHit` lands) | `car/damage.rs` |
| Float ring: soft landings, sea skipping | `car/physics.rs`, `car/skim.rs` |
| Suction's climbing grip | `car/physics.rs` |
| Ram plate's easier props | `terrain/debris.rs` |
| Battery, point defense's draw | `weapons.rs` (`recharge`) |
| Lucky cat | `enemies.rs` |
| Repair kit | `utilities/repair.rs` |
| Ghost's winch ([swamp-ghost.md](swamp-ghost.md)) | `utilities/winch.rs` |

The point defense runs before `fly_hostile_rounds` and shoots only rounds
with a blast that are coming closer. The propeller pushes the body up at its
four corners, on the sea and on rivers and lakes (`TerrainHeight::water`).

The repair kit mends the car slowly while nothing plays or counts as a fight
(`Movement::fight`, `BossFight`) and no enemy has hit it for a few seconds. No
shop sells it: it comes from the armoured train
([railways.md](railways.md#the-station-clock-and-the-armoured-train)).

## The transmitter (`gameplay/transmitter.rs`)

In Adventure each radio mast ([landmarks.md](landmarks.md)) has one piece of it, taken with
`Interact` by a car standing there. Every piece brings light raiders
(`EnemyOrders::scouts`), one more each time. `PIECES` of them make the
`Transmitter` utility, which no shop sells and no drive starts with
(`Utility::sold`). A press calls a helicopter ([hunters.md](hunters.md)): a
boss until one has been shot down, then a friend. It charges for `RECHARGE`
seconds whether fitted or not. `Transmitter` is saved as a `mast <x> <z>` line
per piece and, once the boss is beaten, `ally <seconds to wait>`; before that
the wait is not saved, so a fight lost can be tried again at once.

## The drowned lamp

The wrecks leave it when the player guides them home ([reefs.md](reefs.md)); no
shop sells it. While it burns, raiders see the car from `HIDDEN` of the usual
distance only (`UtilitySlots::shown`).

## Places and shops (`gameplay/shops.rs`)

Wrecked enemies pay `Scrap`. `find_place` keeps the place the car is in
in `NearbyPlace`, with its stock drawn from the seed and the place's region:

- **Farm**: three utilities, one for each slot.
- **Warehouse**, or the market place of a town: four upgrades, and half the
  time a gun. A bought gun goes on the car, and the one there is kept
  (`Loadout::add`).
- **Gas station**: no stock. The interact key repairs the car for free, once a
  day (`visits.rs`, saved as `mended` lines); a town's garage too. Dry gas
  stations are passed over by the guide. Its pumps (`places/pumps.rs`) are
  structures of their own: one that breaks sends `Collapsed`, blows up
  (`weapons/fuel.rs`), and leaves the station dry and without pumps for the
  day.
- **A town's own shops** ([towns.md](towns.md#shops-that-serve-the-player)),
  each at its bay: a gunsmith has four upgrades and a gun, an outfitter three
  utilities, a garage repairs. `SoldWares` numbers each shop's wares from
  `SHELF` times the shop's number, the place's own stock being shop 0.

The HUD shows a prompt there. `Interact` (E) opens `UiLayer::Shop` where
there is stock; the window (`ui/shop.rs`, `ui/screens/shop.rs`) queues
`BuyRequests`, carried out while the drive is paused. Sold wares never come
back (`SoldWares`), and each purchase makes everything 5% of its first price
dearer (`Ware::price`). Zen drives have no scrap, shops or prompts.

The console's `util <name>`, `util all` and `scrap <n>` hand these out.

## Finding the way (`gameplay/navigation.rs`)

`Navigate` (N) cycles the guide through gun shop (warehouse or hill
town), farm, gas station, forecast station and off.
`RoadMap::way` (`terrain/roads/way.rs`) searches from place to place for the
shortest way along the roads to the nearest one, on a background thread since
it may have to route roads. Places with nothing left to sell and the one the
car is in are passed over. Where two roads share a trunk the way turns off at
the fork. Climbs to stations are looked for along every road travelled, and a
car on one is first led down it. Arrows lie at fixed spots on the road ahead, after a row leading to
the road when the car is off it; the HUD's compass shows the goal, or a sign to
turn around when the arrows are behind the camera, and never gives a distance.
Straying 70 m searches again; arriving ends the guide. It is not saved.

## Saves

Version 6 writes a `utility <key>` line per owned utility, an `equip <key>`
line per fitted one, `scrap <n>`, and a `sold <x> <z> <index>` line per sold
ware (the place's region and the position in its stock, so changing how
stock is drawn changes what old saves show as sold). Older saves load with
none of these.
