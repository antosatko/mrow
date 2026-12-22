# Texture credits

`ground_albedo.webp` and `ground_normal.webp` are packed by
`tools/pack_textures.py` from these sets, all CC0 (public domain). The field
soil is from Poly Haven (https://polyhaven.com/a/farm_soil), the rest from
ambientCG (https://ambientcg.com):

| Layer | Set |
| --- | --- |
| Grass ground | Ground037 |
| Dirt | Ground048 |
| Rock | Rock030 |
| Sand | Ground080 |
| Snow | Snow006 |
| Asphalt | Asphalt031 |
| Field soil | farm_soil |
| Town street asphalt | Asphalt028A |
| Town cobbles | PavingStones070 |
| Town paving slabs | PavingStones126A |

`clouds.png` is generated noise from the same script.

`tools/pack_surfaces.py` packs `bridges/` from Poly Haven sets, also CC0
(planks: brown_planks_03, stones: castle_wall_slates, cobbles:
cobblestone_floor_04) and `tunnels/` from Poly Haven's concrete_layers_02 and
ambientCG's Asphalt031, `railways/` from Poly Haven's gravel_floor_02 and
rusty_metal_02, and generates `water.png`.

`towns/` (plaster, brick, ashlar, tiles, slate, paint, iron) is generated from
noise by `tools/make_town_textures.py`.
