//! Bevy's vertex shaders for `StandardMaterial`, of the main pass and of the
//! prepass and shadow maps, with the wind added. Both are here because they
//! have to put every vertex in exactly the same place.

import bevy_pbr::render::{
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::globals,
};

@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

struct Blow {
    // How far plants move, in x: 1 in fair weather.
    strength: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> blow: Blow;

// Where it blows, as in the grass (`GrassWind`).
const DIRECTION: vec2<f32> = vec2(0.9578, 0.2873);
const TAU: f32 = 6.28318530718;

// How far the wind has moved a vertex at `time`. `local` is its place in the
// plant, `root` where the plant stands, `size` its scale, and `loose` what
// `wind.rs` gave leaves. Everything here changes smoothly over the plant but
// the flutter, so that leaves stay on their twigs.
fn blown(local: vec3<f32>, root: vec3<f32>, size: f32, loose: vec2<f32>, time: f32) -> vec3<f32> {
    let along = dot(root.xz, DIRECTION);
    let across = dot(root.xz, vec2(-DIRECTION.y, DIRECTION.x));
    // Gusts roll over the land, so neighbours lean one after the other.
    let gust = 0.5 + 0.3 * sin(along * 0.05 - time * 0.55 + sin(across * 0.03) * 2.0)
        + 0.2 * sin(along * 0.13 - time * 1.3 + across * 0.07);
    let height = max(local.y, 0.0) * size;
    // Each plant also swings at its own time.
    let own = fract(sin(dot(floor(root.xz * 4.0), vec2(12.9898, 78.233))) * 43758.5453) * TAU;
    let swing = sin(time * 1.4 + own);
    let lean = 0.0065 * height * sqrt(height) * (0.35 + gust + 0.35 * swing);
    var offset = vec3(DIRECTION.x * lean, 0.0, DIRECTION.y * lean);
    // Branches rock, more the further out they reach.
    let reach = min(length(local.xz) * size, 4.0) * (0.4 + gust);
    offset.y += 0.018 * reach * sin(time * 2.1 + own + dot(local, vec3(0.9, 0.5, 1.1)));
    let side = 0.012 * reach * sin(time * 1.7 + own + dot(local, vec3(-0.8, 0.6, 0.7)));
    offset.x -= DIRECTION.y * side;
    offset.z += DIRECTION.x * side;
    // Leaves turn about their stems.
    let turn = loose.y * TAU;
    let flutter = 0.045 * loose.x * (0.25 + gust) * size;
    offset += flutter * vec3(
        sin(time * 5.3 + turn),
        sin(time * 6.7 + turn * 3.0),
        cos(time * 4.9 + turn * 2.0),
    );
    return offset * blow.strength.x;
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let root = world_from_local[3].xyz;
    let size = length(world_from_local[1].xyz);
@if(VERTEX_UVS_B)
    let loose = vertex.uv_b;
@else
    let loose = vec2(0.0);

    let still = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    let moved = blown(vertex.position, root, size, loose, globals.time);
    out.world_position = vec4(still.xyz + moved, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);

@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;

@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);
@if(VERTEX_TANGENTS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local, vertex.tangent, vertex_in.instance_index);
@if(VERTEX_COLORS)
    out.color = vertex.color;

// The plant itself stands still, so only the wind moved it.
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) {
    let before = blown(vertex.position, root, size, loose, globals.time - globals.delta_time);
    out.previous_world_position = vec4(still.xyz + before, 1.0);
}

@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);
    return out;
}
