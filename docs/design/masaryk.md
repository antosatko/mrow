# The President Masaryk

The patrol ship (hlídková loď) of the Czechoslovak river flotilla, built by
Škoda at Komárno in 1930-32. The model shows her in **1938**: one mast (the
mainmast was gone by then), grey decks, a dinghy on the stern and no mines.
`tools/blender_masaryk.py` builds `assets/ships/president-masaryk.glb`, with
the paint of her sides and deck from `tools/blender_masaryk_paint.py`.
Where she lies in the game is in [spires.md](spires.md).

The river monitor (`tools/blender_monitor.py`) is a different, invented ship.
Do not take measures from it, though the Masaryk borrows its machine guns,
their turrets and its searchlight.

## Measures

`d` is metres aft of the stem. Heights are over the deck, which is 1.18 m
over the water. The script's constants and tables hold the rest.

| What | Measure |
| --- | --- |
| Hull | 47.5 x 6.0 m, draught 1.07; 50.4 m from anchor boom to rudder |
| Bow | 2.15 m over the water at the stem, stepping down at d 4.6-5.8 |
| Stern | the deck rolls down from d 44.2 to 0.32 m over the water at 47.5 |
| Twin 66 mm turrets | d 10.5 and 37.3; 2.16 m wide, 1.44 high with a 0.42 ribbed base |
| 66 mm barrels | 2.32 m, about 1.0 m showing; -2° to +85° |
| Machine gun turrets | d 13.0, 2.2 m high; d 31.5, 1.82 on a 0.88 deckhouse |
| Conning tower | d 14.0-17.0; bridge floor at 2.87, reaching forward to d 13.4 |
| Searchlight, galley flue | d 15.75, middle at 5.0; d 17.3 to port, top at 5.9 |
| Mast | d 18.8, yard at 7.9, head at 10.6 |
| Funnels | d 21.78, side by side 0.84 m off the middle, 1.25 x 0.95 m, top at 3.7 |
| Dinghy | starboard, d 43.1-48.5 |

She displaced about 214 t, made about 31 km/h and had a crew of 38 to 46.

Colours: light grey hull, upperworks and deck; tan bridge screen; red below
the water; black funnel caps, searchlight and capstans. The name is painted
straight on the hull, with small arms at the stem.

## The raft

The dinghy is a model of its own (`tools/blender_raft.py`), and so are what it
can be fitted with, for use anywhere: `raft.glb`, `raft-gun.glb` (a machine
gun on a stand) and `mine.glb`. It lies on the stern empty, as in 1938, and is
fitted when it is sent out. `gameplay/ships/raft.rs` runs it:

- Code sends a `RaftOrder` with the ship (or none, for the nearest) and
  `RaftTask::Out` with a `Fitting` or nothing, or `RaftTask::Home`. The
  console's `raft`, `raft gun`, `raft mine` and `raft back` do the same.
- With the gun it circles the player and shoots, with rounds like the enemy
  cars'. With the mine it comes as near as the water lets it, lays it, and
  goes home. Empty, it only comes to look. It steers clear of shallows, the
  pier and ships.
- The mine (`HostileMine`, `weapons/hostile.rs`) goes off when the player or an
  enemy comes near, or when it is shot, and hurts both.

The raft lives in the frame of its ship and goes when the ship does.

## Using her parts from code

- Turrets and machine gun mounts are `Turntable`s and turn to the ship's
  `Trained`, which can change at any time; a ship with one also fires its main
  guns now and then (`ships/guns.rs`).
- Machine guns, hers and the raft's, are `MachineGun`s: one given a `target`
  aims and shoots at it (`ships/mounts.rs`). Hers have none so far.
- The searchlight sweeps about its `home` (`ships/lights.rs`).

## Sources

- A broadside from 1935 (palba.cz, thread 893): heights, portholes, funnels,
  and most places along the ship. A photograph from ahead in the same thread:
  bridge, side lamps, anchor.
- M. Hubert's book on the ship (2004; Moravian Library, 2-1145.276), seen only
  as thumbnails: p. 89 a sketch of 1941-43, pp. 90-91 the German plan of her
  as Bechelaren, pp. 98-99 a post-war project at 1:75. They gave the turrets'
  places, the bow's step and the deck's outline, to about 0.3 m.
- The model in the Military History Institute (VHÚ), Prague: colours, stern,
  cowls, skylight.
- valka.cz for the guns; navypedia for the hull's length.

## Uncertain

- **Funnel length.** The 1935 photograph gives about 1.25 m, the VHÚ model up
  to 1.8 m. That they are oval is supported by the p. 89 sketch.
- **Stern.** The plans in the book show it as rebuilt in 1943, so it follows
  photographs from the 1930s and the VHÚ model.
- **Starboard portholes** mirror those to port.
- **Cowls and skylight** follow the VHÚ model, as photographs half hide them.
- **Smaller fittings**, such as hatches, bollards and the bridge's
  instruments, are placed by eye.

The book's earlier pages may hold a plan of her as built, which would settle
the funnels and stern.

## Changing her

1. Fetch the textures with `tools/fetch_textures.py`, change the script, and
   run it as its header says.
2. Keep the nodes' names, listed in the script's header: `ships.rs` trains
   and fires the guns by them, and turns the searchlight.
3. Carry changed measures over to `ships/hitboxes.rs`, `ships/lights.rs` (the
   script prints the portholes), the muzzles in `ships/guns.rs`, and
   `Ship::half` and the mooring lines in `ships.rs`. There z = d - 23.75. The
   raft's place on the stern is in `ships/raft.rs`, its chocks in the script.
