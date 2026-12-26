//! Fog on the pools of the swamps. Each pixel's line of sight is cut to the
//! layer of air the fog can be in and to what stands behind it, and walked in
//! a few steps, each at its own offset so the steps do not show. It lies
//! thick on the water in drifting banks, spills a little over the shores, and
//! thin wisps stand above it. Lamps light up what is about them, and the moon
//! falls into it in slanting beams, which show a little above it too.

import bevy_pbr::render::{
    mesh_view_bindings::{view, globals, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::{get_cascade_index, world_to_directional_light_local},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world},
    utils::interleaved_gradient_noise,
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Fog {
    // Colour, and how much there is.
    color: vec4<f32>,
    // How many pools and lamps, how strongly it takes light, how far it is seen.
    many: vec4<f32>,
    // The way to the moon, and its light.
    moon: vec4<f32>,
    moonlight: vec4<f32>,
    // Middle, radius and water level of each pool.
    pools: array<vec4<f32>, 12>,
    // Where each lamp is and how strong, and its colour.
    lamps: array<vec4<f32>, 12>,
    tints: array<vec4<f32>, 12>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fog: Fog;

const STEPS: i32 = 14;
// How far out from the middle of a pool its fog spreads, in radii.
const SPREAD: f32 = 1.55;
// Height above the water at which the last wisps end, and the beams.
const WISPS: f32 = 9.0;
const TOP: f32 = 16.0;

fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

// The pools whose fog the line of sight crosses.
var<private> crossed: array<i32, 12>;
var<private> crossings: i32 = 0;

// How thick the fog is at `p`, per metre.
fn thickness(p: vec3<f32>) -> f32 {
    var low = 0.0;
    var wisps = 0.0;
    for (var i = 0; i < crossings; i++) {
        let pool = fog.pools[crossed[i]];
        let out = distance(p.xz, pool.xy) / pool.z;
        let here = smoothstep(SPREAD, 0.75, out);
        // Below the water's level it lies as thick as on it.
        let h = max(p.y - pool.w, 0.0);
        low = max(low, here * exp(-h / 1.1));
        wisps = max(wisps, here * exp(-h / 3.2) * smoothstep(WISPS, WISPS * 0.6, h));
    }
    if wisps <= 0.0 {
        return 0.0;
    }
    let t = globals.time;
    let drift = p.xz + vec2(t * 0.45, t * 0.2);
    let bank = value_noise(drift / 19.0) * 0.6
        + value_noise(drift / 7.0 + vec2(p.y * 0.35, -t * 0.03)) * 0.4;
    let torn = smoothstep(0.42, 0.78, value_noise(drift / 11.0 + vec2(31.0, p.y * 0.5)) * 0.65 + bank * 0.35);
    return low * smoothstep(0.22, 0.70, bank) * 0.23 + wisps * torn * 0.062;
}

// Light of the lamps at `p`.
fn lamplight(p: vec3<f32>) -> vec3<f32> {
    var light = vec3(0.0);
    for (var i = 0; i < i32(fog.many.y); i++) {
        let lamp = fog.lamps[i];
        let off = p - lamp.xyz;
        light += fog.tints[i].rgb * lamp.w / (1.0 + dot(off, off) / 14.0);
    }
    return light * fog.many.z * 0.03;
}

// Whether the moon reaches `at`, by one look at its shadow map.
fn moonlit(at: vec3<f32>, view_z: f32) -> f32 {
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let sun = &lights.directional_lights[i];
        if dot((*sun).direction_to_light, fog.moon.xyz) < 0.99
            || ((*sun).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
            continue;
        }
        let cascade = get_cascade_index(i, view_z);
        if cascade >= (*sun).num_cascades {
            return 1.0;
        }
        let place = world_to_directional_light_local(i, cascade, vec4(at, 1.0));
        if place.w == 0.0 {
            return 1.0;
        }
        return sample_shadow_map_hardware(place.xy, place.z, i32((*sun).depth_texture_base_index + cascade));
    }
    return 1.0;
}

// How much of the moon's beams is at `p`: they slant down from gaps in the
// clouds that drift slowly.
fn beam(p: vec3<f32>) -> f32 {
    let moon = fog.moon.xyz;
    let gap = p.xz - moon.xz / max(moon.y, 0.2) * p.y;
    let t = globals.time;
    let open = value_noise(gap / 12.0 + t * 0.015) * 0.75 + value_noise(gap / 5.5 - t * 0.02) * 0.25;
    return smoothstep(0.56, 0.80, open);
}

// How thick the thin air is in which beams show above the fog.
fn thin_air(p: vec3<f32>) -> f32 {
    var most = 0.0;
    for (var i = 0; i < crossings; i++) {
        let pool = fog.pools[crossed[i]];
        let h = max(p.y - pool.w, 0.0);
        let here = smoothstep(SPREAD, 0.9, distance(p.xz, pool.xy) / pool.z);
        most = max(most, here * smoothstep(TOP, 2.0, h));
    }
    return most * 0.012;
}

@vertex
fn vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    // Right at the near plane, in front of everything.
    return vec4(position.xy, 1.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var behind = 0.0;
@if(DEPTH_PREPASS)
    behind = prepass_depth(position, 0u);
    let ndc = frag_coord_to_ndc(position).xy;
    let eye = view.world_position.xyz;
    let to = position_ndc_to_world(vec3(ndc, max(behind, 1e-5))) - eye;
    let ray = normalize(to);
    let far = fog.many.w;
    var end = select(min(length(to), far), far, behind <= 1e-5);
    var start = 0.0;

    // Cut to the round, flat stretches of air over the pools.
    let up = select(ray.y, 1e-5, abs(ray.y) < 1e-5);
    let level = max(dot(ray.xz, ray.xz), 1e-6);
    var first = end;
    var last = start;
    for (var i = 0; i < i32(fog.many.x); i++) {
        let pool = fog.pools[i];
        let off = eye.xz - pool.xy;
        let half_ = dot(off, ray.xz);
        let wide = pool.z * SPREAD;
        let root2 = half_ * half_ - level * (dot(off, off) - wide * wide);
        if root2 <= 0.0 {
            continue;
        }
        let a = (pool.w - 1.5 - eye.y) / up;
        let b = (pool.w + TOP - eye.y) / up;
        let enters = max(max((-half_ - sqrt(root2)) / level, min(a, b)), start);
        let leaves = min(min((-half_ + sqrt(root2)) / level, max(a, b)), end);
        if leaves > enters {
            crossed[crossings] = i;
            crossings++;
            first = min(first, enters);
            last = max(last, leaves);
        }
    }
    start = first;
    end = last;
    if crossings == 0 || fog.color.a <= 0.0 {
        discard;
    }

    var frame = 0u;
@if(TEMPORAL_JITTER)
    frame = globals.frame_count;
    let offset = interleaved_gradient_noise(position.xy, frame);
    var passed = 0.0;
    var glow = vec3(0.0);
    let facing = max(dot(ray, fog.moon.xyz), 0.0);
    // Fog scatters most of it onward, toward who looks at the moon.
    let onward = 0.45 + 1.6 * facing * facing * facing;
    let turn = dot(ray, -view.world_from_view[2].xyz);
    var before = start;
    for (var i = 0; i < STEPS; i++) {
        // Closer steps near the eye.
        let share = f32(i + 1) / f32(STEPS);
        let next = start + (end - start) * share * mix(share, 1.0, 0.35);
        let at = mix(before, next, offset);
        let p = eye + ray * at;
        let seen = fog.color.a * (next - before)
            * smoothstep(1.0, 7.0, at) * smoothstep(far, far * 0.6, at);
        let thick = thickness(p) * seen;
        // Where the steps are longer than beams are wide, they blend into an
        // even glow instead of a pattern of dots.
        let blurred = 0.75 * smoothstep(9.0, 22.0, next - before);
        let shaft = mix(beam(p), 0.2, blurred);
        if shaft > 0.0 {
            let air = thick * 0.35 + thin_air(p) * seen;
            glow += fog.moonlight.rgb * shaft * onward * (1.0 - exp(-air)) * exp(-passed)
                * moonlit(p, -at * turn);
        }
        if thick > 0.0 {
            glow += lamplight(p) * (1.0 - exp(-thick)) * exp(-passed);
            passed += thick;
        }
        before = next;
    }
    let veil = 1.0 - exp(-passed);
    return vec4(fog.color.rgb * veil + glow, veil);
}
