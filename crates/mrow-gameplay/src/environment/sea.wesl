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
//! Vertex red marks inland water, which has no swells but follows its
//! current (the UVs, in metres per second) and is a little brown; blue is how
//! much of it is white water. Green is murk: marsh pools absorb fast in
//! brown, with calm water and no foam.
//! Output is premultiplied alpha: what shows through is only the light the
//! water lets pass.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::{view, globals},
    view_transformations::{depth_ndc_to_view_z, position_world_to_ndc},
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;
@if(VIEW_TRANSMISSION_TEXTURE)
import bevy_pbr::render::mesh_view_bindings::{view_transmission_texture, view_transmission_sampler};
@if(VIEW_TRANSMISSION_TEXTURE)
import bevy_pbr::{render::utils::interleaved_gradient_noise, ssr::raymarch};

struct Water {
    // x, y: distances where the water starts to fade out and is gone.
    fade: vec4<f32>,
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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    // Vertex green: how murky the water is (marsh pools), which also stills it.
    let murk = in.color.g;
    let inland = in.color.r;
    let white = in.color.b;
    var current = vec2(0.0);
@if(VERTEX_UVS_A)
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
    var normal = normalize(vec3(-slope.x, 1.0, -slope.y));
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

    let n_dot_v = clamp(dot(normal, to_eye), 0.0, 1.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - n_dot_v, 5.0);

    pbr_input.N = normal;
    pbr_input.material.base_color = vec4(mix(mix(mix(SCATTER, INLAND_SCATTER, inland) + CREST * smoothstep(-0.5, 1.0, height) * (1.0 - 0.8 * inland), MURKY_SCATTER, murk) * (1.0 - passes), vec3(0.85), foam), 1.0);
    let far_roughness = mix(pbr_input.material.perceptual_roughness, 0.22, 1.0 - detail);
    pbr_input.material.perceptual_roughness = mix(far_roughness, 0.8, foam);
    pbr_input.material.specular_transmission = 0.0;
    var mirrored_light = vec3(0.0);
@if(DEPTH_PREPASS && VIEW_TRANSMISSION_TEXTURE) {
    let seen = mirrored_picture(in.world_position.xyz, reflect(-to_eye, normal), in.position.xy);
    let sure = seen.w * (1.0 - foam);
    mirrored_light = seen.rgb * sure * fresnel;
    pbr_input.specular_occlusion = 1.0 - sure;
}
    var lit = apply_pbr_lighting(pbr_input);
    lit = vec4(lit.rgb + mirrored_light, lit.a);

    // What shows through: light the water passes and the surface does not
    // reflect. The far edge of the sea fades out through vertex alpha, and
    // rivers by each pixel's distance, as the ground does.
    var shown = in.color.a;
    if water.fade.y > water.fade.x {
        let away = length(p - view.world_position.xz);
        shown *= 1.0 - clamp((away - water.fade.x) / (water.fade.y - water.fade.x), 0.0, 1.0);
    }
    let alpha = max(1.0 - (1.0 - fresnel) * passes, foam) * shown;
    lit = vec4(lit.rgb * shown, alpha);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, lit);
    return out;
}
