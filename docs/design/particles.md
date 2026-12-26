# Particles

All fire, smoke, dust, sparks, spray and beams are particles of one pool
(`gameplay/particles.rs`). It is our own rather than a crate: effects here are
hundreds of short bursts a second at any place, whose fire, smoke and water
must sort among each other, be lit by the game's sun, sky, fog and lightning,
and be soft where they meet the ground. Bevy Hanabi and Sprinkles leave the
lighting and soft edges to us and draw each effect or emitter apart.

## Making an effect

- An effect is a function on `Particles` in `particles/recipes.rs` (gunfire,
  impacts, explosions, fires), `recipes/ground.rs` (tyres, landings, engines,
  rockets) or `recipes/water.rs` (splashes, wakes, waterfalls).
- Systems call it with `ResMut<Particles>`; code that has `Commands` uses
  `commands.burst(move |p| particles::splash(p, at, 1.0))`.
- Ask `Particles::some` how many to add: it thins effects out by distance and
  as the pool fills. The pool never holds more than `MOST`.
- What goes on and on takes `dt` and adds particles per second, and is limited
  to where it can be seen (`seen_within`).
- `Particles::flare` adds a short light. The strongest `LAMPS` shine on the
  land through point lights that are always there, and on nearby smoke.
- Small lights that last, such as fireflies ([swamps.md](swamps.md)), are
  `Glint`s: their owner lists them anew each frame in `Particles::glints`.
- The console's `fx <name>` shows an effect ahead of the car
  (`particles/demo.rs`); add new ones there. `time 0.1` slows it down, and
  `tune` lists `fx-sun`, `fx-sky` and `flares`.

## Drawing

`particles/draw.rs` sorts the pool by depth each frame and writes it to one
buffer; `particles.wesl` places a quad for each and shades it by its `Look`.
Colour is premultiplied, so what glows (sparks, flares, beams, fire) and what
covers (smoke, dust, water) are drawn in one call in the right order. The
sheet is drawn after water, mist and all other see-through things but rain
([environment.md](environment.md#draw-order)), and takes the air's fog itself.
A light mirrored in water sorts by where it shows on the water.

- Puffs carry light baked from six sides, mixed by where the sun stands as
  seen by the sprite, so they are shaded by the hour and glow when the sun is
  behind them. Each pixel looks once at the sun's shadow map, so smoke darkens
  in the shade. The volumes are made by `tools/pack_effects.py`.
- Explosions, burning gas and flames are flipbooks in `effects/fire.webp`,
  whose bright parts are made brighter than white so that bloom takes them.
- Thrown water is a puff whose cover is torn into drops as it ages.
- With a depth prepass, what is large fades where it meets solid things.
  Without one (light graphics settings) its edges are cut hard.

Chips and spent casings are solid meshes of their own (`weapons/effects.rs`).
