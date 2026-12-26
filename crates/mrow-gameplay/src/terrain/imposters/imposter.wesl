//! An imposter in the main pass: three upright cards crossed on the prop's
//! axis, each side with the baked view from there. Cuts the silhouette out,
//! fades cards seen edge-on, and lights the baked colour with the baked
//! normal turned to the prop's yaw. `imposter_prepass.wesl` repeats
//! `place_card`, `cut_card` and `card_normal`.

import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
    pbr_fragment::pbr_input_from_standard_material,
};

// Drawn deferred, for raytracing, only the fragment shader here is used, in
// the prepass, and the lighting comes later.
@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

struct Sheet {
    // The variant's layer, in x.
    layer: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sheet: Sheet;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var albedo_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var normal_sampler: sampler;

struct Card {
    world: vec3<f32>,
    // Level, the way the card faces.
    facing: vec3<f32>,
    // How squarely it faces the viewer, 1 straight on, and the prop's yaw.
    square: f32,
    yaw: f32,
}

// A corner (`local` in the mesh) of the card that faces `card_yaw` in the
// prop's own space. The viewer is the camera, or for a shadow cascade, the
// light it looks along.
fn place_card(local: vec3<f32>, card_yaw: f32, world_from_local: mat4x4<f32>) -> Card {
    let x_axis = world_from_local[0].xyz;
    let yaw = atan2(-x_axis.z, x_axis.x);
    var toward = view.world_position - world_from_local[3].xyz;
    if view.clip_from_view[3][3] == 1.0 {
        toward = view.world_from_view[2].xyz;
    }
    let level = toward.xz / max(length(toward.xz), 1e-4);
    var out: Card;
    out.world = (world_from_local * vec4(local, 1.0)).xyz;
    out.facing = vec3(sin(yaw + card_yaw), 0.0, cos(yaw + card_yaw));
    out.square = dot(level, out.facing.xz);
    out.yaw = yaw;
    return out;
}

// Cuts the card's silhouette out, and dithers it away as it turns edge-on:
// the other cards then face the viewer and stand in. Returns its colour.
fn cut_card(uv: vec2<f32>, square: f32, position: vec2<f32>) -> vec3<f32> {
    let texel = textureSample(albedo_texture, albedo_sampler, uv, i32(sheet.layer.x));
    let noise = fract(52.9829189 * fract(dot(floor(position), vec2(0.06711056, 0.00583715))));
    if texel.a < 0.5 || smoothstep(0.12, 0.42, square) <= noise {
        discard;
    }
    return texel.rgb;
}

// The baked normal, turned from the model's own space by the prop's yaw.
fn card_normal(uv: vec2<f32>, yaw: f32) -> vec3<f32> {
    let texel = textureSample(normal_texture, normal_sampler, uv, i32(sheet.layer.x)).xyz;
    let n = normalize(texel * 2.0 - 1.0);
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3(n.x * c + n.z * s, n.y, -n.x * s + n.z * c);
}

@if(!PREPASS_PIPELINE)
@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let b = place_card(vertex.position, vertex.uv_b.x, world_from_local);
    out.world_position = vec4(b.world, 1.0);
    out.position = position_world_to_clip(b.world);
    out.world_normal = b.facing;
    out.uv = vertex.uv;
    out.uv_b = vec2(b.square, b.yaw);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    let color = cut_card(in.uv, in.uv_b.x, in.position.xy);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let n = card_normal(in.uv, in.uv_b.y);
    pbr_input.material.base_color = vec4(color, 1.0);
    pbr_input.world_normal = n;
    pbr_input.N = n;
    // As in `leaf_normals.rs`.
    pbr_input.material.clearcoat_perceptual_roughness = 0.2;
@if(PREPASS_PIPELINE)
    return deferred_output(in, pbr_input);
@else {
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
}
