# Blender-authored content

| File | Use |
| --- | --- |
| `worlds/start.glb` | Placed at the world origin when a game starts (scene 0). The start area is flat within 30 m of the origin. |
| `props/tree.glb`, `props/rock.glb` | Replace the primitive trees and rocks scattered on the terrain. Variants `tree-1.glb`, `tree-2.glb`, ... are used too; each takes a species by file name (`Species::of_model` in `gameplay/terrain/vegetation.rs`: `tree-2`, `tree-4` and `tree-7` are conifers, `tree-3`, `tree-6` and `tree-8` birch or aspen, `tree-10` and `tree-11` willows, the rest broadleaves), so a new variant needs a line there. Model them standing on the origin, about 6 m (tree) or 1.5 m (rock) tall, with transforms applied: the game draws every mesh primitive at the prop's origin and ignores node transforms and components. |
| `props/bush.glb` | Replaces the four primitive bush looks, with variants `bush-1.glb`, ... alike; with four files, each takes one look in turn (hazel, juniper, thorn, willow). `tools/make_trees.mjs` builds the shipped ones. Same rules as `tree.glb`; about 1.5 m tall. |
| `props/dead_tree.glb` | Replaces the primitive dead trees of swamps, with variants `dead_tree-1.glb`, ... alike. Same rules as `tree.glb`; about 5 m tall, bare. |
| `props/<fixture>.glb` | Road furniture and farm kit ([fixtures.md](../../docs/design/fixtures.md)); each kind appears only when its file exists. Same rules as `tree.glb`, at real size, length along X. `tools/blender_props.py`, `tools/blender_farm.py` and `tools/blender_landmarks.py` build the shipped ones. |
| `props/town-kit.glb` | The parts town buildings are dressed with, one mesh each, found by name ([towns.md](../../docs/design/towns.md#buildings)). `tools/blender_towns.py` builds it and documents the frames and the `<surface>:<role>` material names. A renamed part or material needs the same change in `gameplay/terrain/towns/`. |
| `props/street-lamp.glb`, `garden-fence.glb`, `bandstand.glb`, `parked-car.glb`, ... | What stands in towns: fixtures as above, front towards +Z; fences and hedges are 2.4 m long. `garden-fence` and its variants are a picket fence, a wall, a hedge and boards, in that order. `tools/blender_street.py` builds the shipped ones. |
| `props/sea-lantern.glb`, `parapet-lantern.glb`, `rune-stone.glb`, `cairn.glb`, `way-shrine.glb`, `rowboat.glb` | What lines the sea road over the Spires: fixtures as above, but front towards +X. A lantern's glass is its first material, which the game lights. `tools/blender_wayside.py` builds the shipped ones. |
| `props/serpent-pillar.glb`, `sea-jaws.glb` | Serpent carvings among the Spires, like the above; the jaws have the water level at their origin. `tools/blender_serpent.py` builds the shipped ones. |
| `props/pier.glb`, `pier-head.glb` | The pier's two halves, 40 m each along +X, the deck's top at height 0. The car drives on boxes in `terrain/fixtures/pier.rs`, which must keep the same measures. `tools/blender_pier.py` builds the shipped ones. |
| `ships/president-masaryk.glb`, `omd.glb` | A river monitor and the gunboats OMd 1 and 2, as named nodes at real size: bow towards -Z, waterline at height 0. `ships.rs` finds nodes by name and holds the shapes cars touch, which must keep the same measures. `tools/blender_masaryk.py` and `tools/blender_omd.py` build them and document which nodes turn, tilt or come apart. |
| `ships/president-masaryk-wreck.glb`, `omd-wreck.glb` | The same ships as derelicts; nothing places them yet. Every turret, gun and searchlight node keeps its name, pivot and measures, so `ships.rs` can train and fire them. The monitor lacks `flag-fore`, `flag-main` and mines 2, 5 and 8, and the lamps of `ships/lights.rs` do not fit the broken masts. `tools/wreck_ships.py` makes them from the two files above, so run it again after changing those. |
| `vehicles/<model>.glb` | The look of a vehicle (`hatchback`, `rally`, `truck`). In car space: forward -Z, origin at the body collider's centre. Mesh 0 is the body, mesh 1 one whole wheel, tyre and rim, of radius 1 with its axle on X and the hub facing +X; its origin is the wheel mount, so the tyre may sit inward of it. Material 0 is the player's paint, material 1 the enemies'. The wheels go where `VehicleSpec::axle` says, so set it to match the arches. `tools/blender_vehicles.py` builds the shipped ones. |
| `props/barn.glb`, `farmhouse.glb`, `tall-silo.glb` | A farm's buildings, at real size, standing on the origin with the front facing +Z; primitives stand in without them. The colliders stay those of `places/layout.rs`. `tools/blender_buildings.py` builds the shipped ones. |
| `props/warehouse.glb`, `container.glb`, `gas-station.glb`, `weather-station.glb`, `rest-shelter.glb`, `parking-sign.glb` | The other places, used as the farm's buildings are. The warehouse, gas station and forecast station each hold the whole site in its own frame (road along X, site towards -Z). Numbered variants (`warehouse-1.glb`, ...) are picked by the site's seed. `tools/blender_places.py` builds the shipped ones. |
| `props/train-engine.glb`, `train-coach.glb`, `rail-station.glb`, `station-lamp.glb`, `station-fence.glb`, `station-board.glb`, `crossing-sign.glb`, `crossing-post.glb` | Railways. Engine and coach stand on the rails, middle at the origin, front towards -Z. The station holds both platforms and the building in the frame of its track: track along X at the bed's height, town towards -Z, colliders in `places/layout/rail_station.rs`. What a car knocks over on the platforms has its foot at the origin: the lamp and the board face +Z, the fence is 4 m along X. The sign faces +Z; the post is the same from every side. `tools/blender_railway.py` builds the shipped ones. |
| `utilities/<key>.glb` | The look of a utility on the car, one mesh per moving or glowing part in the order `utilities/model/files.rs` lists; primitives stand in without it. `tools/blender_gadgets.py` builds the shipped ones and documents their frames. |
| `weapons/<kind>.glb` | The look of a turret (`machine-gun`, `cannon`, `scattergun`, `railgun`, `mortar`), one mesh per moving part in the order `weapons/model/files.rs` lists; primitives stand in without it. `tools/blender_guns.py` builds the shipped ones and documents their frames. |

## Authoring components

Start the game in a debug build, open Blender's Skein panel, and run **Fetch a
Remote Type Registry** while the game is running.

| Component type path | Use |
| --- | --- |
| `mrow::gameplay::world::CarSpawn` | On an Empty in `start.glb`: where a new game's car starts. It faces the Empty's forward (Blender -Y). |

Avian's `ColliderConstructor` and `ColliderConstructorHierarchy` components
can be added in Blender to give authored meshes collision.
