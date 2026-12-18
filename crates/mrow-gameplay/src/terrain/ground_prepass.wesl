//! The ground in the depth prepass: depth, normal, and motion for exactly
//! the pixels `ground.wesl` draws. Depth left where the ground has faded out
//! would keep the sky and water from drawing there, and distant land would
//! show as flat silhouettes.

import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    render::pbr_prepass_functions::calculate_motion_vector,
    render::mesh_view_bindings::view,
};
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

// The uniform, dither matrix, and test below match `ground.wesl`.
struct Ground {
    tile: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ground: Ground;

const DITHER: vec4<u32> = vec4(0x0a020800u, 0x060e040cu, 0x09010b03u, 0x050d070fu);

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    if ground.tile.w > ground.tile.z {
        let distance = length(in.world_position.xz - view.world_position.xz);
        let fade = (distance - ground.tile.z) / (ground.tile.w - ground.tile.z);
        let cell = vec2<u32>(in.position.xy) % 4u;
        let threshold = (DITHER[cell.y] >> (cell.x * 8u)) & 0xffu;
        if fade * 16.0 >= f32(16u - threshold) {
            discard;
        }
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
