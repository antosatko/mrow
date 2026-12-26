//! The sea surface. Water looks like water through four things a plain
//! shiny material lacks:
//! - waves: two long swells plus three layers of a wave texture bend the
//!   surface normal so reflections break up, more where gusts pass;
//! - Fresnel: little reflection looking down into it, a mirror at a low
//!   angle (`apply_pbr_lighting` with water's F0 of 0.02);
//! - depth colour: light passing through water loses red first, so shallow
//!   water is clear and deep water dark blue-green. The thickness comes
//!   from the depth prepass behind the surface;
//! - foam where the water meets the land and on the highest crests.
//! Where the camera has a copy of the picture without water
//! (`ScreenSpaceTransmission`), reflections of the world are looked up in it
//! (`mirrored_picture`); the sky's come from the environment map.
//! The lighting is `water_light`, not Bevy's `apply_pbr_lighting`: with that,
//! Intel Xe graphics hang where rivers are drawn over the sea.
//! Vertex red marks inland water, which has no swells but follows its
//! current (the UVs, in metres per second) and is a little brown; blue is how
//! much of it is white water. Green is murk: marsh pools absorb fast in
//! brown, with calm water and no foam.
//! Over the Reefs the sea has a mesh of its own, known by its second pair of
//! texture coordinates, and the plain disc is left out there. Its vertices
//! carry the swell of `terrain/reefs/surf.rs`: in `uv` how many seconds a
//! wave needs to get there and how high it is, in `uv_b` how far the shore is
//! and how much waves break, in the normal the way they run. It rises and
//! falls (`surf_lift`), and foams where the waves break.
//! Output is premultiplied alpha: what shows through is only the light the
//! water lets pass.

import bevy_pbr::render::{
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::{view, globals},
    view_transformations::{depth_ndc_to_view_z, position_world_to_clip, position_world_to_ndc},
};
@if(!CONTACT_SHADOWS)
import bevy_pbr::render::{
    clustered_forward as clustering, mesh_view_types, pbr_ambient, pbr_lighting as lighting, shadows,
    mesh_view_bindings::{clustered_lights, lights},
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    pbr_types::PbrInput,
};
@if(!CONTACT_SHADOWS && ENVIRONMENT_MAP)
import bevy_pbr::light_probe::environment_map;
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;
@if(VIEW_TRANSMISSION_TEXTURE)
import bevy_pbr::render::mesh_view_bindings::{view_transmission_texture, view_transmission_sampler};
@if(VIEW_TRANSMISSION_TEXTURE)
import bevy_pbr::{render::utils::interleaved_gradient_noise, ssr::raymarch};

struct Water {
    // x, y: distances where the water starts to fade out and is gone; z: how
    // hard it rains; w: 1 while rays light what is under it.
    fade: vec4<f32>,
    // The sea the Reefs draw themselves: its middle, and the way out to sea.
    reef: vec4<f32>,
    // x, y: half its size along the shore and out, 0 for none; z: how much
    // higher than usual its waves run.
    surf: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var waves_sampler: sampler;

// Light lost per metre of water, red to blue.
const ABSORPTION: vec3<f32> = vec3(0.45, 0.10, 0.06);
// Colour of the light water scatters back.
const SCATTER: vec3<f32> = vec3(0.015, 0.06, 0.07);
// What sunlight coming through the crests of waves adds to it.
const CREST: vec3<f32> = vec3(0.02, 0.085, 0.075);
// And what water full of air bubbles does, about breaking waves.
const AERATED: vec3<f32> = vec3(0.07, 0.24, 0.23);
// The same for murky marsh water, stained brown by peat and silt: opaque
// within half a metre.
const MURKY_ABSORPTION: vec3<f32> = vec3(4.0, 4.6, 6.5);
const MURKY_SCATTER: vec3<f32> = vec3(0.05, 0.045, 0.018);
// And for rivers and lakes, tinged by the soil they run over.
const INLAND_ABSORPTION: vec3<f32> = vec3(0.55, 0.26, 0.34);
const INLAND_SCATTER: vec3<f32> = vec3(0.022, 0.05, 0.036);
const FOAM_DEPTH: f32 = 0.5;
// Seconds the waves of a current are carried along before they start afresh.
const CARRY: f32 = 3.0;

// Seconds from wave to wave over the Reefs, and the part of them after which
// the crest passes, as in `terrain/reefs/surf.rs`.
const PERIOD: f32 = 6.0;
const CRESTED: f32 = 0.42;

// Integer hash of a lattice point: exact at any distance from the origin,
// unlike sin()-based hashes, which turn blocky far out.
fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

// Value noise and its gradient: (value, d/dx, d/dy).
fn noise_gradient(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let a = hash(i);
    let b = hash(i + vec2(1.0, 0.0));
    let c = hash(i + vec2(0.0, 1.0));
    let d = hash(i + vec2(1.0, 1.0));
    let k = a - b - c + d;
    return vec3(
        a + (b - a) * u.x + (c - a) * u.y + k * u.x * u.y,
        du * vec2((b - a) + k * u.y, (c - a) + k * u.x),
    );
}

fn value_noise(p: vec2<f32>) -> f32 {
    return noise_gradient(p).x;
}

// Surface slope (d height / dx, d height / dz) of one long swell.
fn swell(p: vec2<f32>, t: f32, direction: vec2<f32>, wavelength: f32, steepness: f32) -> vec2<f32> {
    let k = 6.2831853 / wavelength;
    // Deep-water waves travel at sqrt(g / k).
    let speed = sqrt(9.81 / k);
    let d = normalize(direction);
    return d * steepness * cos(k * (dot(d, p) - speed * t));
}

// Slope of the rings that raindrops leave: in each cell of a grid one drop
// after another falls, each somewhere else.
fn rain_rings(p: vec2<f32>, t: f32, size: f32, rain: f32) -> vec2<f32> {
    let q = p / size;
    let cell = floor(q);
    let own = hash(cell + 71.0);
    let turns = t / 0.8 + own * 9.0;
    let turn = fract(turns);
    let drop = cell + floor(turns) * vec2(13.0, 7.0);
    if hash(drop + 5.0) > rain {
        return vec2(0.0);
    }
    let middle = 0.3 + 0.4 * vec2(hash(drop), hash(drop + 23.0));
    let off = fract(q) - middle;
    let far = length(off);
    // Two waves run outward and die down before the edge of the cell.
    let wave = (far - turn * 0.3) / 0.06;
    let ring = sin(wave * 3.14159265) * exp(-wave * wave * 0.5);
    let left = (1.0 - turn) * (1.0 - turn) * smoothstep(0.3, 0.2, far);
    return off / max(far, 1e-3) * ring * left;
}

// The wave tile laid over the water, `size` metres wide, turned by `angle` and
// drifting along its waves: slope along world x and z, height (-1 to 1), and
// foam lace (0 to 1).
fn wave_layer(p: vec2<f32>, t: f32, size: f32, angle: f32, speed: f32) -> vec4<f32> {
    let c = cos(angle);
    let s = sin(angle);
    let uv = (vec2(c * p.x + s * p.y, c * p.y - s * p.x) - vec2(speed * t, 0.0)) / size;
    let texel = textureSample(waves, waves_sampler, uv);
    let slope = texel.xy * 2.0 - 1.0;
    return vec4(c * slope.x - s * slope.y, s * slope.x + c * slope.y, texel.z * 2.0 - 1.0, texel.w);
}

// `wave_layer` carried along by `current`. A picture that only slid along
// would shear where the current changes, so two are carried for a while each
// and take turns, one fading out as it starts afresh (after Vlachos, "Water
// Flow in Portal 2", 2010).
fn carried_layer(p: vec2<f32>, t: f32, size: f32, angle: f32, speed: f32, current: vec2<f32>, inland: f32) -> vec4<f32> {
    let turn = vec2(t / CARRY, t / CARRY + 0.5);
    let phase = fract(turn);
    // Each start somewhere else on the tile, so the turns do not show.
    let start = floor(turn) * inland * size;
    let first = wave_layer(p - current * (phase.x - 0.5) * CARRY + start.x * vec2(0.37, 0.61), t, size, angle, speed);
    let second = wave_layer(p - current * (phase.y - 0.5) * CARRY + start.y * vec2(0.37, 0.61) + inland * size * 0.43, t, size, angle, speed);
    return mix(first, second, abs(phase.x * 2.0 - 1.0));
}

// How big a wave is: some come in greater than the rest.
fn wave_size(index: f32) -> f32 {
    return 0.72 + 0.28 * sin(index * 2.1 + 2.0 * sin(index * 0.7));
}

// How far a wave has risen, 0 to 1, a part `turn` of a period after its
// trough: steep before and long behind where it breaks.
fn surf_bump(turn: f32, breaking: f32) -> f32 {
    let rise = sin(pow(turn, mix(1.0, 0.8, breaking)) * 3.14159265);
    return pow(rise * rise, mix(1.2, 2.6, breaking));
}

// How far the swell lifts the sea; the twin of `Surf::lift`.
fn surf_lift(late: f32, high: f32, breaking: f32) -> f32 {
    let turns = (globals.time - late) / PERIOD;
    let bump = surf_bump(fract(turns), breaking);
    return high * water.surf.z * (2.0 * wave_size(floor(turns)) * bump - 0.6);
}

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(in.position, 1.0));
@if(VERTEX_UVS_B)
    world.y += surf_lift(in.uv.x, in.uv.y, in.uv_b.y);
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
@if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(in.normal, packed.instance_index);
@if(VERTEX_UVS_A)
    out.uv = in.uv;
@if(VERTEX_UVS_B)
    out.uv_b = in.uv_b;
@if(VERTEX_TANGENTS)
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, in.tangent, packed.instance_index);
@if(VERTEX_COLORS)
    out.color = in.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, world_from_local[3]);
    return out;
}

// What a ray from `start` along `direction` meets of the picture without
// water, and in `w` how sure that is: 0 where it meets the sky or leaves the
// screen.
@if(DEPTH_PREPASS && VIEW_TRANSMISSION_TEXTURE)
fn mirrored_picture(start: vec3<f32>, direction: vec3<f32>, pixel: vec2<f32>) -> vec4<f32> {
    var ray = raymarch::depth_ray_march_new_from_depth(view.viewport.zw);
    raymarch::depth_ray_march_from_cs(&ray, position_world_to_ndc(start));
    raymarch::depth_ray_march_to_ws_dir(&ray, direction);
    ray.linear_steps = 24u;
    ray.linear_march_exponent = 1.5;
    ray.bisection_steps = 5u;
    ray.use_secant = true;
    ray.jitter = interleaved_gradient_noise(pixel, globals.frame_count);
    // A step covers more ground far away.
    ray.depth_thickness_linear_z = 1.0 + 0.1 * length(start - view.world_position);
    let met = raymarch::depth_ray_march_march(&ray);
    if !met.hit {
        return vec4(0.0);
    }
    let color = textureSampleLevel(view_transmission_texture, view_transmission_sampler, met.hit_uv, 0.0).rgb;
    let edge = smoothstep(vec2(1.0), vec2(0.85), abs(met.hit_uv * 2.0 - 1.0));
    return vec4(color, edge.x * edge.y);
}

// What `apply_pbr_lighting` does for a surface like water: lamps, sun and
// moon with their shadows, the sky, and ambient light.
@if(!CONTACT_SHADOWS)
fn water_light(in: PbrInput) -> vec4<f32> {
    let base = in.material.base_color;
    let roughness = in.material.perceptual_roughness;
    let n_dot_v = max(dot(in.N, in.V), 0.0001);
    let f0 = 0.16 * in.material.reflectance * in.material.reflectance;
    let shadowed = (in.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u;

    var surface: lighting::LightingInput;
    surface.layers[0].NdotV = n_dot_v;
    surface.layers[0].N = in.N;
    surface.layers[0].R = reflect(-in.V, in.N);
    surface.layers[0].perceptual_roughness = roughness;
    surface.layers[0].roughness = lighting::perceptualRoughnessToRoughness(roughness);
    surface.P = in.world_position.xyz;
    surface.V = in.V;
    surface.diffuse_color = base.rgb;
    surface.metallic = 0.0;
    surface.F0_dielectric = f0;
    surface.F0_metallic = base.rgb;
    surface.F_ab = lighting::F_AB(roughness, n_dot_v);

    let view_z = dot(vec4(
        view.view_from_world[0].z,
        view.view_from_world[1].z,
        view.view_from_world[2].z,
        view.view_from_world[3].z,
    ), in.world_position);
    var near = clustering::unpack_clusterable_object_index_ranges(
        clustering::view_fragment_cluster_index(in.frag_coord.xy, view_z, in.is_orthographic)
    );

    var light = pbr_ambient::ambient_light(
        in.world_position, in.N, in.V, n_dot_v, base.rgb, f0, roughness, in.diffuse_occlusion,
    );
    for (var i = near.first_point_light_index_offset; i < near.first_spot_light_index_offset; i += 1u) {
        let id = clustering::get_clusterable_object_id(i);
        var shadow = 1.0;
        if shadowed && (clustered_lights.data[id].flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = shadows::fetch_point_shadow(id, in.world_position, in.world_normal, in.frag_coord.xy);
        }
        light += lighting::point_light(id, &surface, true, true) * shadow;
    }
    for (var i = near.first_spot_light_index_offset; i < near.first_rect_light_index_offset; i += 1u) {
        let id = clustering::get_clusterable_object_id(i);
        var shadow = 1.0;
        if shadowed && (clustered_lights.data[id].flags & mesh_view_types::POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = shadows::fetch_spot_shadow(
                id, in.world_position, in.world_normal, clustered_lights.data[id].shadow_map_near_z, in.frag_coord.xy,
            );
        }
        light += lighting::spot_light(id, &surface, true) * shadow;
    }
    for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
        var shadow = 1.0;
        if shadowed && (lights.directional_lights[i].flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
            shadow = shadows::fetch_directional_shadow(i, in.world_position, in.world_normal, view_z, in.frag_coord.xy)
                * in.directional_shadow_factor;
        }
        light += lighting::directional_light(i, &surface, true) * shadow;
    }
@if(ENVIRONMENT_MAP) {
    let sky = environment_map::environment_map_light(&surface, &near, false);
    light += sky.diffuse * in.diffuse_occlusion + sky.specular * in.specular_occlusion;
}
    return vec4(light * view.exposure, base.a);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
@if(!VERTEX_UVS_B) {
    if water.surf.x > 0.0 {
        let off = p - water.reef.xy;
        let out_ = water.reef.zw;
        let along = vec2(dot(off, vec2(-out_.y, out_.x)), dot(off, out_));
        if all(abs(along) < water.surf.xy) {
            discard;
        }
    }
}
    // Vertex green: how murky the water is (marsh pools), which also stills it.
    let murk = in.color.g;
    let inland = in.color.r;
    let white = in.color.b;
    var current = vec2(0.0);
@if(VERTEX_UVS_A && !VERTEX_UVS_B)
    current = in.uv;
    let swift = length(current);
    let t = globals.time;
    let distance = length(in.world_position.xyz - view.world_position);

    // Fine chop fades with distance, where it would only shimmer; the
    // surface gets rougher instead, which is what the eye sees of waves too
    // small to make out.
    let detail = 1.0 / (1.0 + distance / 40.0);
    // Three layers of the tile at sizes and angles that never line up, so it
    // does not show that it repeats.
    let drift = 1.0 - 0.75 * inland;
    let broad = wave_layer(p, t, 31.0, 0.35, 2.2 * drift);
    let middle = carried_layer(p, t, mix(11.3, 7.1, inland), -0.75, 1.3 * drift, current, inland);
    let fine = carried_layer(p, t, mix(3.7, 2.9, inland), 1.3, 0.7 * drift, current, inland);
    // Gusts roughen some stretches and leave others smooth.
    let gust = smoothstep(0.25, 0.75, value_noise(p / 37.0 + t * 0.03) * 0.65 + value_noise(p / 13.0 - t * 0.05) * 0.35);
    let still = 1.0 - 0.75 * murk;
    // Lakes only ripple; rivers ripple more the faster they run.
    let chop = mix(1.0, min(0.35 + 0.22 * swift + 0.6 * white, 1.5), inland);
    let slope = ((swell(p, t, vec2(1.0, 0.3), 23.0, 0.04)
        + swell(p, t, vec2(-0.5, 1.0), 14.0, 0.03)) * (1.0 - inland)
        + chop * (broad.xy * 0.3 * (1.0 - 0.7 * inland) + middle.xy * 0.26 + fine.xy * 0.2 * detail) * mix(0.55, 1.2, gust)) * still;
    let height = broad.z * 0.55 + middle.z * 0.45;
    var tilt = slope;
    let rain = water.fade.z * smoothstep(45.0, 12.0, distance);
    if rain > 0.0 {
        tilt += (rain_rings(p, t, 0.95, water.fade.z) + rain_rings(p + 0.31, t, 0.6, water.fade.z)) * 1.3 * rain;
    }
    // The swell of the Reefs: its slope, how far it has risen, and the
    // seconds since the last crest passed.
    var risen = 0.0;
    var breaking = 0.0;
    var since = PERIOD;
    var offshore = 100.0;
    var greatness = 0.0;
@if(VERTEX_UVS_B) {
    // Lighting takes the surface as level: the normal carries the way.
    pbr_input.world_normal = vec3(0.0, 1.0, 0.0);
    let packed = in.world_normal;
    let slowness = clamp(0.25 * length(packed.xz) / max(packed.y, 0.05), 0.0, 0.8);
    let way = packed.xz / max(length(packed.xz), 1e-3);
    offshore = in.uv_b.x;
    breaking = in.uv_b.y;
    let turns = (t - in.uv.x) / PERIOD;
    let turn = fract(turns);
    greatness = wave_size(floor(turns));
    risen = surf_bump(turn, breaking) * greatness * min(in.uv.y / 0.42, 1.6);
    let step = 0.01;
    let rise = surf_bump(min(turn + step, 1.0), breaking) - surf_bump(max(turn - step, 0.0), breaking);
    let climb = rise / (2.0 * step * PERIOD) * 2.0 * greatness * in.uv.y * water.surf.z;
    tilt -= way * climb * slowness;
    since = fract(turns - CRESTED) * PERIOD;
}
    var normal = normalize(vec3(-tilt.x, 1.0, -tilt.y));
    // Seen at a low angle, the backs of waves would mirror what is below the
    // horizon. Real ones hide behind the next wave, which mirrors the sky.
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let mirrored = reflect(-to_eye, normal);
    if mirrored.y < 0.04 && to_eye.y > 0.0 {
        let raised = normalize(vec3(mirrored.x, 0.04 - 0.4 * min(mirrored.y, 0.0), mirrored.z));
        normal = normalize(to_eye + raised);
    }

    // Water between the surface and what is behind it, along the view.
    var thickness = 100.0;
@if(DEPTH_PREPASS)
    thickness = max(
        depth_ndc_to_view_z(in.position.z) - depth_ndc_to_view_z(prepass_depth(in.position, 0u)),
        0.0,
    );
    let through = exp(-mix(mix(ABSORPTION, INLAND_ABSORPTION, inland), MURKY_ABSORPTION, murk) * thickness);
    let passes = (through.r + through.g + through.b) / 3.0;

    // Foam along the shore, broken up and drifting.
    let froth = value_noise(p * 1.7 + vec2(t * 0.3, t * 0.2)) * 0.6 + value_noise(p * 4.1 - t * 0.4) * 0.4;
    let lace = max(wave_layer(p, t, 5.3, 0.9, 0.25).w, fine.w * 0.8);
    let shore = (1.0 - smoothstep(0.0, FOAM_DEPTH * 2.0, thickness)) * smoothstep(0.3, 0.6, froth);
    // And torn off the highest crests where the wind is up.
    let caps = smoothstep(0.5, 0.95, height) * gust * 0.7 * (1.0 - inland);
    // Rapids: foam wherever the water breaks, in streaks the current carries.
    let torn = max(fine.w, middle.w) * 0.8 + smoothstep(-0.2, 0.6, height) * 0.5;
    let rapids = white * smoothstep(0.75 - 0.6 * white, 1.1 - 0.5 * white, torn);
    // Still inland water laps at its shore without foaming.
    let lapping = shore * (0.2 + lace) * mix(1.0, clamp(0.15 + 0.2 * swift, 0.0, 0.7), inland);
    let foam = clamp(lapping + caps * lace + rapids, 0.0, 1.0) * (1.0 - murk);

    // Surf: a white roller on the crest, the torn sheet it leaves behind,
    // foam that the waves keep washing about the rocks, and long streaks of
    // it drifting off. `air` is what is beaten under: milky green water.
    var surf_foam = 0.0;
    var white_shade = 1.0;
    var air = 0.0;
@if(VERTEX_UVS_B) {
    let swirl = vec2(value_noise(p / 5.1 + t * 0.07), value_noise(p / 5.1 - t * 0.06 + 19.0)) - 0.5;
    let q = p + swirl * 3.2;
    let coarse_lace = wave_layer(q, t, 9.7, 0.6, 0.12).w;
    let fine_lace = wave_layer(q, t, 4.1, 2.1, 0.18).w;
    let cells = value_noise(q * 0.55 + t * 0.05) * 0.5 + value_noise(q * 1.7 - t * 0.09) * 0.3
        + value_noise(q * 5.3) * 0.2;
    let web = clamp(max(coarse_lace, fine_lace * 0.9) * 0.55 + cells * 0.62, 0.0, 1.0);
    let force = breaking * min(in.uv.y / 0.5, 1.3) * mix(0.75, 1.15, greatness) * min(water.surf.z, 1.4);
    let ragged = value_noise(p * 0.33 + 3.0) * 0.6 + value_noise(p * 1.3) * 0.4;
    // Seconds since the crest, less where it has yet to come; torn along its
    // front, which is steep, and thinning to lace behind.
    let past = (fract((t - in.uv.x) / PERIOD) - CRESTED) * PERIOD + (ragged - 0.5) * 0.9 + (web - 0.5) * 0.5;
    let front = smoothstep(-0.75, -0.35, past);
    let thick = front * exp(-max(past, 0.0) * 1.15) * smoothstep(0.12, 0.62, force + 0.5 * (ragged - 0.5));
    let grain = value_noise(q * 3.1 + vec2(t * 0.6, -t * 0.4)) * 0.55 + value_noise(q * 8.7 - t * 0.8) * 0.45;
    let torn_web = clamp(web * 0.7 + grain * 0.45, 0.0, 1.0);
    let roller = smoothstep(1.0 - thick * 0.96, 1.22 - thick * 0.96, torn_web);
    // How much of the water is covered where: the web closes as it grows.
    let sheet = force * exp(-since * 0.55) * 0.85;
    let near = smoothstep(10.0, 0.5, offshore + 3.0 * (ragged - 0.5));
    let wash = near * (0.30 + 0.50 * exp(-since * 0.45)) * clamp(in.uv.y / 0.35, 0.25, 1.0);
    let drifting = smoothstep(34.0, 6.0, offshore) * 0.20 * smoothstep(0.35, 0.7, value_noise(p / 11.0 + t * 0.02));
    let covered = max(max(sheet, wash), drifting);
    let edge = 1.0 - covered;
    surf_foam = clamp(max(roller, smoothstep(edge, edge + 0.24, web + 0.08) * min(0.25 + covered * 1.3, 1.0)), 0.0, 1.0);
    white_shade = mix(1.0, 0.62 + 0.45 * torn_web, 0.85);
    air = clamp(max(sheet, wash) * 1.1 + thick * 0.8, 0.0, 1.0);
    // Light comes through the thin crest of a wave that stands up.
    air = max(air, 0.55 * smoothstep(0.45, 1.0, risen) * breaking);
}
    let foam_all = max(foam, surf_foam);
    let n_dot_v = clamp(dot(normal, to_eye), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0);

    pbr_input.N = normal;
    pbr_input.material.base_color = vec4(mix(mix(mix(SCATTER, INLAND_SCATTER, inland) + CREST * smoothstep(-0.5, 1.0, height) * (1.0 - 0.8 * inland), MURKY_SCATTER, murk) * (1.0 - passes) + AERATED * air, vec3(0.85) * white_shade, foam_all), 1.0);
    let far_roughness = mix(pbr_input.material.perceptual_roughness, 0.22, 1.0 - detail);
    pbr_input.material.perceptual_roughness = mix(far_roughness, 0.8, foam_all);
    pbr_input.material.specular_transmission = 0.0;
    var mirrored_light = vec3(0.0);
@if(DEPTH_PREPASS && VIEW_TRANSMISSION_TEXTURE) {
    let seen = mirrored_picture(in.world_position.xyz, reflect(-to_eye, normal), in.position.xy);
    let sure = seen.w * (1.0 - foam_all);
    mirrored_light = seen.rgb * sure * fresnel;
    pbr_input.specular_occlusion = 1.0 - sure;
}
    var lit = vec4(0.0);
@if(CONTACT_SHADOWS)
    lit = apply_pbr_lighting(pbr_input);
@if(!CONTACT_SHADOWS)
    lit = water_light(pbr_input);
    lit = vec4(lit.rgb + mirrored_light, lit.a);

    // What shows through: light the water passes and the surface does not
    // reflect. The far edge of the sea fades out through vertex alpha, and
    // rivers by each pixel's distance, as the ground does.
    var shown = in.color.a;
    if water.fade.y > water.fade.x {
        let away = length(p - view.world_position.xz);
        shown *= 1.0 - clamp((away - water.fade.x) / (water.fade.y - water.fade.x), 0.0, 1.0);
    }
    var bed = 1.0;
    // Shadow maps have the water shade its bed from the sun. Rays do not know
    // there is water.
    if water.fade.w > 0.0 {
        bed = 0.35 + 0.65 * exp(-thickness * 1.2);
    }
    let alpha = max(1.0 - (1.0 - fresnel) * passes * bed * (1.0 - 0.55 * air), foam_all) * shown;
    lit = vec4(lit.rgb * shown, alpha);

    var out: FragmentOutput;
    // Bevy mixes in the air's fog as if the colour were not premultiplied,
    // which would light up water that is clear or fading out.
    let cover = max(lit.a, 1e-4);
    let fogged = main_pass_post_lighting_processing(pbr_input, vec4(lit.rgb / cover, lit.a));
    out.color = vec4(fogged.rgb * cover, lit.a);
    return out;
}
