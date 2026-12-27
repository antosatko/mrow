# Environment

`gameplay/environment/` owns the sun, the sky, the sea, and the clouds.
Ground and grass are in [terrain.md](terrain.md), and how the weather changes
all this in [weather.md](weather.md). What follows describes a fair day.

## Sky and light (`sky.rs`)

Bevy's procedural `Atmosphere` draws the sky, and the camera's
`AtmosphereEnvironmentMapLight` (512 px, sharp enough for calm water to
mirror) turns that sky into the ambient light and reflections, so shadows are
sky-blue and water reflects the sky. Sun, sky, haze, and ambient light come
from one model and always agree; only bad weather adds fog of its own. The atmosphere is scaled by `AIR_SCALE`
(atmosphere metres per world metre) so its haze grows over the few hundred
metres the world loads, while the sky looks as from the ground. A light, low
Mie haze term on Earth's air gives distance depth without washing out the
land.

The sun is at real sunlight strength; the atmosphere dims and warms it. The camera uses HDR, the
default tonemapper, and faint bloom so only what is brighter than white glows.
The look is meant to be bright and colourful rather than exact: `EXPOSURE` is
over a stop brighter than the textbook sunlight value, which left the sky
grey, `vivid_colors` raises saturation, and `SKY_FILL` (`air.rs`) lightens
shadows. Clouds and haze are unlit, so their colours do not follow
`EXPOSURE`; change them with it.

## Day and night (`gameplay/day.rs`)

`Day::at` gives the light of an hour: where the sun or the moon stands, its
brightness and colour, and a tint. The hour comes from the weather's clock
(`Weather::day`), two minutes of driving each, and drives start at 15:00, so
saves need nothing more. One directional light is the sun and, at night, the
moon: the moon rises where the sun set and goes back to where it will rise, so
nothing jumps, and a low one shines brighter, so twilight is never darker than
the night (`LEAST`). The exposure does not
follow, so moonlight is far brighter than the real one (`MOONLIGHT`) and lamps
have one brightness for day and night. The sky dims with the light by itself, but what the camera clears to shines through it;
unlit things (haze, mist, clouds, rain) must take `Day::tint`. The cloud sheet
draws the stars. The console's `hour 23` stops the day at an hour, `hour auto`
lets it go on.

## Sea (`sea.rs`)

A disc at `WATER_LEVEL` that follows the car, fading (vertex alpha) to
clear at the end of `visible_range`, like the land. `sea.wesl` bends the
normal with two long swells and three drifting layers of a wave tile
(`assets/textures/water.png`, from `tools/pack_surfaces.py`; the finest fades
with distance into roughness), stronger where gusts pass, brightens the
crests, reflects with water's
Fresnel (F0 0.02), absorbs light by the water's thickness from the depth
prepass (red first, so shallows are clear and depths blue-green), and adds
lacy foam near the shore and on the highest crests. Vertex green marks murky marsh water
([swamps.md](swamps.md)), which absorbs fast in brown, moves less, and has
no foam; red marks rivers and lakes ([rivers.md](rivers.md)). It blends with premultiplied alpha, so only light the
water passes shows through.

Over the Reefs the disc is left out and the same material draws a mesh with
real waves ([reefs.md](reefs.md)).

From Medium reflections up, water also mirrors what is on the screen: the
camera's `ScreenSpaceTransmission` has Bevy draw water after copying the
picture without it, and `sea.wesl` marches the mirrored ray through the depth
prepass with Bevy's `ssr::raymarch` and looks it up in that copy. What it does
not find comes from the sky's reflection map. Everything else that is smooth
gets screen-space reflections from Bevy (see graphics settings). DLSS below
full resolution misplaces the water, as Bevy's pass ignores the smaller size.

River water fades per pixel over `visible_range`, like the ground.

## Draw order

What is see-through writes no depth, so what is drawn later covers it. Layers
too large to sort by the distance of their middles have a fixed place, from
`gameplay/draw_order.rs`: clouds, the sea, rivers, then everything else by
distance, then the mist of the Spires, the swamps' ground fog, the swamps' ghost, particles,
and rain. The ghost alone writes depth, so that its near side hides its insides. Particles come after the mist but may be within or behind it, so their
shader puts back the mist and the beams before each of them
(`mist_before` in `mist_air.wesl`). A new layer of that kind gets a constant there, returned from its
material's `depth_bias`. Do not order a mesh by moving it: Bevy looks up its
middle only when its mesh or material changes. A `StandardMaterial` also
moves its surface by the bias, so an extension of it must set the pipeline's
bias back to 0. With reflections on, water is drawn in a pass before all
other see-through things (`specular_transmission`), so what belongs behind
it, as the clouds do, must be in that pass too.

## Clouds (`clouds.rs`, `clouds.wesl`)

A sheet at `CLOUD_HEIGHT` follows the camera. It reads the tileable noise
`assets/textures/clouds.png` (from `tools/pack_textures.py`) through the
afternoon sun's light-texture projection (`CAST`), and the sun carries a `DirectionalLightTexture`
built from the same noise and `COVERAGE`, so in the afternoon every
cloud's shadow lands where it blocks the sun, and near there at other hours. The wind moves the
sun's translation (wrapped to one tile) and the sheet's alike. The sun's scale sets the
tile size; shadow cascades use only its rotation. Light textures need the
`pbr_light_textures` and `pbr_clustered_decals` Bevy features. Without the
noise texture there are no clouds.

## Lamps (`gameplay/lamps.rs`)

`LampLevel` rises with the night and with the gloom and haze of
`Weather::look`, fully on in fog, rain and storms. A
`Lamp` is a point light that shines only near the camera; `LampGlass` marks a
mesh whose material glows at any distance (street and station lamps, the
lamps of warehouses and gas stations, cars' lights). Which model part is glass
is listed by part index (`Fixture::lamp`, `Building::lamps`), so those models
must keep their part order. A knocked-over `LampPost` goes dark. Beacons on
masts and the lamps in tunnels are always on. `car/lights.rs` fits every car
with lenses placed as in `tools/blender_vehicles.py` and one beam.

## Graphics settings (`gameplay/graphics.rs`)

`GraphicsSettings` (in `PlayerSettings`) holds what the player can change. A
`Preset` sets everything that costs speed: anti-aliasing (none, FXAA, SMAA,
TAA), ambient occlusion, shadows, bloom, view distance, and the grass's
distance, density and shadows, and the size of the sky's reflection map
(64 to 1024 px; Bevy redraws it every frame, so it is a large cost on
integrated GPUs). High is the look described here. The
defaults match no preset: they look further with lighter effects. On an
integrated GPU the defaults take the Low preset instead (`preferences`), so
graphics settings missing from `settings.txt` load as Low there. Matters of taste (sharpening, motion blur, raindrops on the lens,
field of view, brightness, gamma, contrast, saturation) and the window are
left alone by presets, as is whether there is grass at all, and the colour controls multiply the designed values.
Systems there write them to the camera, the sun and the window when they
change; the terrain reads its own. Rain in the air and on the
lens is fainter without TAA (`rain_strength`), also while raytracing.
The Cinematic preset is Ultra seeing as far as it can, plus the `cinematic`
setting (`graphics/cinematic.rs`): sunbeams in a box of air around the
camera, contact shadows, a lens's fringes and dark corners, and exposure that
makes up for a third of what the picture is brighter or darker than usual, so
storms stay dark. The free camera also focuses, on what is in the middle of
the picture; driving keeps everything sharp.

Screen-space reflections (`graphics/mirrors.rs`, on from High) have wet roads,
mud and car paint mirror what is on the screen, by Bevy's
`ScreenSpaceReflections`. Those need opaque things drawn deferred, so this and
raytracing share that way of drawing, and `mirrors.rs` decides on it. A new
opaque material must write the G-buffer (`deferred_output`) and be passed to
`redraw_with_mirrors`; a new camera that shows such things needs a
`DepthPrepass` and `DeferredPrepass` meanwhile, as the car preview's does,
which shows no such reflections itself. Without TAA they are
grainy. Leaves and other rough things are left out, and see-through ones keep
the sky's reflection only if smoother than 0.105 or rougher than 0.6. `tune`
lists `mirror-depth` and `mirror-steps`. Bevy's shader adds the sky's reflection
a second time to what is outside that range, so `mirrors.rs` mends it as it
loads and logs an error if a new Bevy has changed it.

With the `raytracing` feature (`cargo cinematic`) and a card that can, the
Cinematic preset lights the world by rays instead (`graphics/raytracing.rs`):
Bevy's Solari traces sunlight, bounced light and reflections, and DLSS Ray
Reconstruction takes the noise off. Building it needs NVIDIA's DLSS SDK
(`DLSS_SDK` in `.cargo/config.toml`), the Vulkan SDK and LLVM. While it is on,
opaque materials draw deferred, so a custom material must write the G-buffer
too. Rays hit a simpler scene of their own (`raytracing/scene.rs`): copies of
the nearest chunks' meshes in flat colours, made from what carries
`RaySource`. A copy must be as detailed as what is drawn close up, or it lies
partly before it and shades it black: steep ground and rocks switch versions
with distance. Grass is not in it, and the nearest lamps enter it as glowing
balls (`raytracing/lamps.rs`), since Solari knows no point lights and picks
among its lights evenly, so many lamps would starve the sun. Headlights, the
other lamps and the distance fog are added in a pass of their own after it
(`raytracing/finish.rs`). Rays know `StandardMaterial` only: an extended one
needs `rays_see` (`raytracing/tints.rs`) with the colour it has on average.
Solari's shaders are mended as they load (`raytracing/shader.rs`); leaves are
marked in the G-buffer so that rays start clear of them. After it is switched
off, a camera draws deferred for some more frames, as Bevy panics at materials
not prepared again yet. Every camera that
draws into the window's HDR picture must have the same
`CameraMainTextureUsages` (`share_picture`), or they stop sharing it.

Render scale (`render_scale.rs`, also left alone by presets) draws the 3D
view below 100 % into an image at that share of the window's pixels, which a
sprite stretches over the window under the interface; the interface camera
still draws at full resolution. It cuts the cost that grows with pixels: the
ground's shader and the overdraw of leaves.
