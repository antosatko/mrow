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
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> clouds: Clouds;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var noise_sampler: sampler;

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
    let fair = mix(vec3(1.0, 0.99, 0.97), vec3(0.66, 0.69, 0.75), thick * 0.55);
    // A closed sky keeps some shape: darker bellies where the noise is high.
    let closed = clouds.haze.rgb * (0.75 + 0.5 * detail - 0.35 * smoothstep(0.3, 0.8, base));
    let color = mix(fair, closed, clamp(clouds.shade.x * 1.8, 0.0, 1.0));
    let overhead = step(view.world_position.y, in.world_position.y);
    let cloud = wisps * horizon * 0.95 * overhead;

    // Haze thickens toward the horizon and covers the skirt and floor; thick fog
    // reaches overhead.
    let far = mix(1.0, smoothstep(1200.0, 7000.0, distance), overhead);
    let haze = clouds.haze.a * max(far, clouds.shade.y * clouds.shade.y * 0.92);
    let alpha = haze + cloud * (1.0 - haze);
    let mixed = (clouds.haze.rgb * haze + color * cloud * (1.0 - haze)) / max(alpha, 1e-4);
    pbr_input.material.base_color = vec4(mixed, alpha);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, pbr_input.material.base_color);
    return out;
}
