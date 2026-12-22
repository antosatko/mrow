//! An imposter in the depth prepass and shadow maps: the same cards and
//! silhouette as `imposter.wesl`, whose `place_card`, `cut_card` and
//! `card_normal` are repeated here.

import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    render::{
        mesh_functions,
        mesh_view_bindings::view,
        view_transformations::position_world_to_clip,
        pbr_prepass_functions::calculate_motion_vector,
    },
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

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var b = place_card(vertex.position, vertex.uv_b.x, world_from_local);
    // Half a card's width.
    let reach = length(vertex.position.xz) * length(world_from_local[1].xyz);
    if view.clip_from_view[3][3] == 1.0 {
        // In a shadow cascade the cards stand off along the light, behind
        // the prop: they throw the same shadow, but none onto each other.
        b.world -= view.world_from_view[2].xyz * reach;
    }
// Drawn deferred, for raytracing, the cards are drawn nearer the camera than
// they stand, along its line of sight: amid the prop, the copy that rays hit
// would keep them in the shade.
@if(DEFERRED_PREPASS)
    b.world += normalize(view.world_position - b.world) * reach;
    out.world_position = vec4(b.world, 1.0);
    out.position = position_world_to_clip(b.world);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
    out.uv = vertex.uv;
    out.uv_b = vec2(b.square, b.yaw);
@if(NORMAL_PREPASS_OR_DEFERRED_PREPASS)
    out.world_normal = b.facing;
// Props stand still; the camera's own motion is in the view matrices.
@if(MOTION_VECTOR_PREPASS)
    out.previous_world_position = out.world_position;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);
    return out;
}

// Drops pixels outside the silhouette, and those the handoff dithers out.
fn cut(in: VertexOutput) {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    _ = cut_card(in.uv, in.uv_b.x, in.position.xy);
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    cut(in);
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(card_normal(in.uv, in.uv_b.y) * 0.5 + vec3(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
// Shadow maps run a fragment shader only to discard; they write no colour.
@else
@fragment
fn fragment(in: VertexOutput) {
    cut(in);
}
