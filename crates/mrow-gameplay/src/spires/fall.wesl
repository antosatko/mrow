//! Falling water, as threads that stretch while they speed up and break into
//! veils below, and (`SPRAY`) the puffs that rise where it lands: quads that
//! turn to the camera, drift off and thin out. The mesh's texture coordinates
//! and normals carry what `terrain/spires/falls.rs` says.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::{view, globals},
    view_transformations::{position_world_to_clip, depth_ndc_to_view_z},
};
import bevy_pbr::render::pbr_functions::visibility_range_dither;
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> kind: vec4<f32>;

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

@vertex
fn vertex(packed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let in = decompress_vertex(packed, packed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(packed.instance_index);
    var world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(in.position, 1.0));
    out.uv = in.uv;
@if(SPRAY) {
    // How far through its life the puff is: they start at their own times.
    let size = length(in.normal);
    let drift = in.normal.xz / max(size, 1e-3);
    let start = fract(sin(dot(in.position.xz, vec2(12.99, 78.23))) * 437.58);
    let life = fract(globals.time * 0.17 + start);
    let way = normalize((world_from_local * vec4(drift.x, 0.0, drift.y, 0.0)).xz + 1e-5);
    let out_by = life * 7.0 * size;
    world += vec4(way.x * out_by, life * 6.0 * size, way.y * out_by, 0.0);
    let wide = mix(1.25, 4.5, life) * size;
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    world += vec4((right * in.uv.x + up * in.uv.y) * wide, 0.0);
    out.world_normal = vec3(0.0, 1.0, 0.0);
    // The share of its life, for how thick it is.
    out.uv = in.uv + vec2(floor(life * 64.0) * 4.0, 0.0);
}
@else {
    out.world_normal = mesh_functions::mesh_normal_local_to_world(in.normal, packed.instance_index);
}
    out.world_position = world;
    out.position = position_world_to_clip(world.xyz);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = packed.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        packed.instance_index, world_from_local[3]);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var color = vec3(0.88, 0.92, 0.94);
    var alpha = 0.0;
@if(SPRAY) {
    let turn = floor((in.uv.x + 1.5) / 4.0);
    let life = turn / 64.0;
    let at = vec2(in.uv.x - turn * 4.0, in.uv.y);
    alpha = sin(life * 3.1416) * 0.20 * pow(max(1.0 - dot(at, at), 0.0), 1.5)
        * (0.6 + 0.8 * value_noise(at * 2.3 + in.world_position.xz));
@if(DEPTH_PREPASS) {
    // Soft where it meets the rock.
    let gap = depth_ndc_to_view_z(in.position.z) - depth_ndc_to_view_z(prepass_depth(in.position, 0u));
    alpha *= clamp(gap / 2.5, 0.0, 1.0);
}
}
@else {
    let x = in.uv.x;
    let fallen = in.uv.y;
    let run = sqrt(max(fallen, 0.0) + 1.0) * 5.0 - globals.time * 5.2;
    let threads = value_noise(vec2(x * 9.0 + value_noise(vec2(x * 3.0, run * 0.4)) * 1.5, run * 0.8));
    let fine = value_noise(vec2(x * 26.0, run * 1.9));
    let sheets = value_noise(vec2(x * 4.0, run * 0.33));
    let body = threads * 0.45 + fine * 0.3 + sheets * 0.45;
    let edge = 1.0 - pow(abs(x * 2.0 - 1.0), 2.6);
    let thin = smoothstep(0.0, 60.0, fallen);
    alpha = smoothstep(0.20 + 0.18 * thin, 0.72, body * (0.45 + 0.75 * edge)) * smoothstep(0.0, 0.25, edge) * 0.93;
    color = mix(vec3(0.55, 0.66, 0.72), vec3(0.96, 0.98, 0.98), body);
}
    if alpha < 0.003 {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4(color, alpha);
    // White water glows from within: lit alike from every side.
    pbr_input.N = normalize(mix(normalize(in.world_normal), vec3(0.0, 1.0, 0.0), 0.6));
    var out: FragmentOutput;
    // Foam scatters what light it gets: the shade's blue shows only faintly.
    let lit = apply_pbr_lighting(pbr_input);
    let white = vec3(dot(lit.rgb, vec3(0.2126, 0.7152, 0.0722)));
    let foam = vec4(mix(lit.rgb, white, 0.65), lit.a);
    out.color = main_pass_post_lighting_processing(pbr_input, foam);
    return out;
}
