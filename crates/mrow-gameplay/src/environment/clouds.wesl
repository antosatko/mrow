//! The cloud sheet: coverage from the cloud noise through the sun's
//! light-texture projection (the same lookup the cloud shadows use), with
//! finer noise for wispy edges, greyer where thick, and faded toward the
//! horizon, or into the haze there when the weather closes in. Unlit: a thin
//! sheet has no meaningful normal to light.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::view,
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::main_pass_post_lighting_processing,
};

struct Clouds {
    light_from_world: mat4x4<f32>,
    shape: vec4<f32>,
    // The haze at the horizon: its colour, and how much there is.
    haze: vec4<f32>,
    // x: how dark the clouds are; y: how thick the air is.
    shade: vec4<f32>,
    // What the hour leaves of their colour, and how bright the stars are.
    light: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> clouds: Clouds;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var noise_sampler: sampler;

fn hash3(p: vec3<f32>) -> vec3<f32> {
    let q = bitcast<vec3<u32>>(vec3<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u) ^ (q.z * 2798796415u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    let a = (h ^ (h >> 15u)) * 0x846ca68bu;
    let b = (a ^ (a >> 13u)) * 0x9e3779b1u;
    let c = (b ^ (b >> 14u)) * 0x85ebca6bu;
    return vec3<f32>(vec3<u32>(a, b, c) >> vec3(8u)) / 16777216.0;
}

// The stars seen along `ray`: few of many small cells hold one, near its
// middle so that no cell cuts it off.
fn stars(ray: vec3<f32>) -> vec3<f32> {
    let p = ray * 110.0;
    let cell = floor(p);
    let chance = hash3(cell);
    if chance.x > 0.035 {
        return vec3(0.0);
    }
    let star = normalize(cell + 0.5 + (chance.yzx - 0.5) * vec3(0.3)) * 110.0;
    let size = 0.10 + 0.10 * chance.z * chance.z;
    let light = exp(-dot(p - star, p - star) / (size * size * 0.35));
    let color = mix(vec3(0.7, 0.82, 1.0), vec3(1.0, 0.86, 0.7), chance.y);
    return color * light * (0.25 + 1.6 * chance.z * chance.z * chance.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let local = (clouds.light_from_world * vec4(in.world_position.xyz, 1.0)).xy;
    let uv = local * vec2(-0.5, 0.5) + 0.5;
    let base = textureSample(noise_texture, noise_sampler, uv).r;
    let detail = textureSample(noise_texture, noise_sampler, uv * 6.3 + vec2(0.37, 0.71)).r;
    let cover = smoothstep(clouds.shape.x, clouds.shape.y, base);
    let wisps = clamp(cover * (0.7 + 0.6 * detail), 0.0, 1.0);

    let distance = length(in.world_position.xz - view.world_position.xz);
    let horizon = 1.0 - smoothstep(clouds.shape.z, clouds.shape.w, distance);

    let thick = smoothstep(0.4, 1.0, cover);
    let fair = mix(vec3(2.6, 2.56, 2.5), vec3(1.5, 1.6, 1.8), thick * 0.55);
    // A closed sky keeps some shape: darker bellies where the noise is high.
    let closed = clouds.haze.rgb * (0.75 + 0.5 * detail - 0.35 * smoothstep(0.3, 0.8, base));
    let color = mix(fair * clouds.light.rgb, closed, clamp(clouds.shade.x * 1.8, 0.0, 1.0));
    let overhead = step(view.world_position.y, in.world_position.y);
    let cloud = wisps * horizon * 0.95 * overhead;

    // Haze thickens toward the horizon and covers the skirt and floor; thick fog
    // reaches overhead.
    let far = mix(1.0, smoothstep(1200.0, 7000.0, distance), overhead);
    let haze = clouds.haze.a * max(far, clouds.shade.y * clouds.shade.y * 0.92);
    let alpha = haze + cloud * (1.0 - haze);
    var light = clouds.haze.rgb * haze + color * cloud * (1.0 - haze);
    // Stars shine through what is open, and take just enough cover to show.
    var veil = alpha;
    if clouds.light.a > 0.0 && overhead > 0.5 {
        let ray = normalize(in.world_position.xyz - view.world_position.xyz);
        let star = stars(ray) * clouds.light.a * (1.0 - alpha) * smoothstep(0.05, 0.3, ray.y);
        light += star;
        veil = max(alpha, clamp(max(star.r, max(star.g, star.b)), 0.0, 1.0));
    }
    pbr_input.material.base_color = vec4(light / max(veil, 1e-4), veil);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
