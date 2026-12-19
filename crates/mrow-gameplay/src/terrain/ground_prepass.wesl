//! The ground in the depth prepass: depth, normal, and motion for exactly
//! the pixels `ground.wesl` draws. Depth left where the ground has faded out
//! would keep the sky and water from drawing there, and distant land would
//! show as flat silhouettes.

import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    render::pbr_prepass_functions::calculate_motion_vector,
    render::mesh_view_bindings::view,
};

// The uniform, dither matrix, and test below match `ground.wesl`.
struct Ground {
    tile: vec4<f32>,
    wet: vec4<f32>,
    lod: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ground: Ground;

const DITHER: vec4<u32> = vec4(0x0a020800u, 0x060e040cu, 0x09010b03u, 0x050d070fu);

// Whether a pixel is not drawn: past the ground's fade into the sky (by
// its distance across the land, so the far edge is a circle, not chunks),
// or outside this level of detail's band (by its distance from the camera,
// `lod.rs`). Both fade with a 4x4 ordered dither; a level fading in keeps
// exactly the pixels the one fading out drops.
fn cut(p: vec3<f32>, position: vec2<f32>) -> bool {
    let cell = vec2<u32>(position) % 4u;
    let threshold = f32(16u - ((DITHER[cell.y] >> (cell.x * 8u)) & 0xffu));
    if ground.tile.w > ground.tile.z {
        let distance = length(p.xz - view.world_position.xz);
        let fade = (distance - ground.tile.z) / (ground.tile.w - ground.tile.z);
        if fade * 16.0 >= threshold {
            return true;
        }
    }
    let distance = length(p - view.world_position);
    let fade_in = (distance - ground.lod.x) / (ground.lod.y - ground.lod.x);
    let fade_out = (distance - ground.lod.z) / (ground.lod.w - ground.lod.z);
    return fade_in * 16.0 < threshold || fade_out * 16.0 >= threshold;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    if cut(in.world_position.xyz, in.position.xy) {
        discard;
    }

    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {}
