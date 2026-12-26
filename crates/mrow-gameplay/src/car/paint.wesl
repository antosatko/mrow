//! The player's paint on a car part. The part's own colour texture holds its
//! dirt and shading on a neutral grey, and its metal channel is 1 where the
//! paint has chipped off to bare metal; the paint is laid over the rest.
//! Patterns are worked out in car space (forward is -Z), so that they run on
//! from one part to the next.

import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
import bevy_pbr::render::mesh_functions::get_local_from_world;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

// Drawn deferred, for raytracing, this runs in the prepass and leaves the
// lighting to later.
@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Coat {
    color: vec4<f32>,
    second: vec4<f32>,
    // Where the part stands on the car.
    offset: vec3<f32>,
    // As in `parts/paint.rs`.
    pattern: u32,
    finish: u32,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> coat: Coat;

// The grey parts are baked in, sRGB 0.8.
const NEUTRAL: f32 = 0.604;
const GLOSS: u32 = 0u;
const MATTE: u32 = 1u;
const METALLIC: u32 = 2u;

fn hash(p: vec3<f32>) -> f32 {
    let q = bitcast<vec3<u32>>(vec3<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u) ^ (q.z * 2798796415u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let near = mix(
        mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let far = mix(
        mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(near, far, u.z);
}

// 1 where `x` is above 0, with an edge one pixel wide.
fn above(x: f32) -> f32 {
    let soft = max(fwidth(x), 1e-5);
    return smoothstep(-0.5 * soft, 0.5 * soft, x);
}

// The paint at `p` on a surface facing `n`, both in car space.
fn pattern(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let first = coat.color.rgb;
    let second = coat.second.rgb;
    // Worked out for all, as derivatives must not depend on a branch.
    let stripes = above(0.075 - abs(abs(p.x) - 0.13));
    let band = max(above(0.055 - abs(p.y + 0.04)), above(0.008 - abs(p.y + 0.125)));
    let lower = above(-0.055 - p.y);
    // Seen from the side, from above, or from an end.
    let facing = abs(n);
    let flank = facing.x > max(facing.y, facing.z);
    let end = facing.z > max(facing.x, facing.y);
    let flat_place = select(select(p.xz, p.xy, end), p.zy, flank);
    let cells = flat_place / 0.17;
    let cell_edge = min(above(fract(cells.x) - 0.5) + 2.0 * above(fract(cells.y) - 0.5), 3.0);
    let slant = abs(fract((p.z + p.y + abs(p.x)) / 0.34) - 0.5) - 0.25;
    let hazard = above(slant);
    let blotch = noise(p * 3.1 + 7.0) * 0.65 + noise(p * 7.3) * 0.35;
    let blotch_dark = noise(p * 3.7 + 31.0) * 0.65 + noise(p * 8.1 + 3.0) * 0.35;
    // Tongues of fire licking back from the nose.
    let along = p.z + 1.9;
    let across = select(p.x * 5.2, p.y * 7.5, flank);
    let sway = across + 0.35 * sin(along * 5.0 + across);
    let tongue = pow(abs(sin(sway * 1.7)), 1.6) * 0.95 + 0.35 * sin(sway * 0.9 + 1.0);
    let fire = 0.35 + max(tongue, 0.0) - along;
    let heart = above(fire - 0.2);
    let flame = above(fire);
    let flame_rim = above(fire + 0.035);
    let camouflage = above(blotch - 0.52);
    let camouflage_dark = above(blotch_dark - 0.62);

    switch coat.pattern {
        case 1u: {
            return mix(first, second, select(stripes, 0.0, flank));
        }
        case 2u: {
            return mix(first, second, band);
        }
        case 3u: {
            return mix(first, second, lower);
        }
        case 4u: {
            let two = mix(first, second, camouflage);
            return mix(two, min(first, second) * 0.45, camouflage_dark);
        }
        case 5u: {
            let rim = mix(first, second * 0.45, flame_rim);
            return mix(mix(rim, second, flame), min(second * 1.5 + 0.05, vec3(1.0)), heart);
        }
        case 6u: {
            // Odd where just one of the two halves is.
            let odd = cell_edge > 0.5 && cell_edge < 2.5;
            return select(first, second, odd);
        }
        case 7u: {
            return mix(first, second, hazard);
        }
        default: {
            return first;
        }
    }
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let local_from_world = get_local_from_world(in.instance_index);
    let p = (local_from_world * vec4(in.world_position.xyz, 1.0)).xyz + coat.offset;
    let n = normalize((local_from_world * vec4(in.world_normal, 0.0)).xyz);

    let baked = pbr_input.material.base_color.rgb;
    let bare = smoothstep(0.35, 0.65, pbr_input.material.metallic);
    let grain = pbr_input.material.perceptual_roughness;
    var color = pattern(p, n) * baked / NEUTRAL;
    var roughness = 0.0;
    var metallic = 0.0;
    var worn_off = bare;
    if coat.finish == GLOSS {
        roughness = clamp(grain * 0.55, 0.12, 0.6);
    } else if coat.finish == MATTE {
        roughness = clamp(0.62 + grain * 0.35, 0.7, 1.0);
        color *= 0.95;
    } else if coat.finish == METALLIC {
        roughness = clamp(0.16 + grain * 0.35, 0.22, 0.6);
        metallic = 0.72;
        color = color * 1.15 + 0.01;
    } else {
        // Sun-bleached, with rust eating in from ragged patches.
        let patches = noise(p * 4.3) * 0.55 + noise(p * 13.0) * 0.3 + noise(p * 41.0) * 0.15;
        let rust = smoothstep(0.60, 0.66, patches);
        let edge = smoothstep(0.55, 0.60, patches);
        let grey = dot(color, vec3(0.3, 0.55, 0.15));
        color = mix(color, vec3(grey), 0.28) * (0.75 + 0.45 * noise(p * 2.0 + 11.0));
        color = mix(color, vec3(0.30, 0.27, 0.24) * baked, edge * 0.8);
        color = mix(color, mix(vec3(0.20, 0.075, 0.025), vec3(0.075, 0.03, 0.018), noise(p * 27.0)) * baked * 1.6, rust);
        roughness = mix(clamp(0.5 + grain * 0.35, 0.5, 1.0), 0.95, rust);
        worn_off = bare * (1.0 - rust);
    }
    pbr_input.material.base_color = vec4(mix(color, baked, worn_off), 1.0);
    pbr_input.material.metallic = mix(metallic, pbr_input.material.metallic, worn_off);
    pbr_input.material.perceptual_roughness = mix(roughness, grain, worn_off);

@if(PREPASS_PIPELINE)
    return deferred_output(in, pbr_input);
@else {
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
}
