//! An imposter in the depth prepass and shadow maps: the same turned quad
//! and silhouette as `imposter.wesl`, whose `billboard`, `sample_sheet` and
//! `turn` are repeated here. In a shadow cascade the quad faces the light,
//! so it casts the shadow of the side the sun sees.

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
    grid: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sheet: Sheet;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var albedo_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var normal_sampler: sampler;

const TAU: f32 = 6.28318530718;

struct Billboard {
    world: vec3<f32>,
    facing: vec3<f32>,
    view: f32,
    yaw: f32,
}

fn billboard(local: vec3<f32>, world_from_local: mat4x4<f32>) -> Billboard {
    let origin = world_from_local[3].xyz;
    let scale = length(world_from_local[1].xyz);
    let x_axis = world_from_local[0].xyz;
    let yaw = atan2(-x_axis.z, x_axis.x);
    var toward = view.world_position - origin;
    if view.clip_from_view[3][3] == 1.0 {
        toward = view.world_from_view[2].xyz;
    }
    var level = vec2(toward.x, toward.z);
    if dot(level, level) < 1e-8 {
        level = vec2(0.0, 1.0);
    }
    level = normalize(level);
    let right = vec3(level.y, 0.0, -level.x);
    var out: Billboard;
    out.world = origin + (right * local.x + vec3(0.0, local.y, 0.0)) * scale;
    out.facing = vec3(level.x, 0.0, level.y);
    let views = sheet.grid.x;
    let v = (yaw - atan2(level.x, level.y)) * views / TAU;
    out.view = v - floor(v / views) * views;
    out.yaw = yaw;
    return out;
}

struct Texel {
    albedo: vec4<f32>,
    normal: vec3<f32>,
}

fn cell_uv(index: f32, uv: vec2<f32>) -> vec2<f32> {
    let columns = sheet.grid.y;
    let cell = vec2(index - floor(index / columns) * columns, floor(index / columns));
    return (cell + uv) / sheet.grid.yz;
}

fn sample_sheet(uv: vec2<f32>, view_index: f32) -> Texel {
    let views = sheet.grid.x;
    let layer = i32(sheet.grid.w);
    let a = floor(view_index);
    let b = select(a + 1.0, 0.0, a + 1.0 >= views);
    let t = view_index - a;
    let uv_a = cell_uv(a, uv);
    let uv_b = cell_uv(b, uv);
    var out: Texel;
    out.albedo = mix(
        textureSample(albedo_texture, albedo_sampler, uv_a, layer),
        textureSample(albedo_texture, albedo_sampler, uv_b, layer),
        t,
    );
    let normal = mix(
        textureSample(normal_texture, normal_sampler, uv_a, layer).xyz,
        textureSample(normal_texture, normal_sampler, uv_b, layer).xyz,
        t,
    );
    out.normal = normalize(normal * 2.0 - 1.0);
    return out;
}

fn turn(n: vec3<f32>, yaw: f32) -> vec3<f32> {
    let c = cos(yaw);
    let s = sin(yaw);
    return vec3(n.x * c + n.z * s, n.y, -n.x * s + n.z * c);
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    var b = billboard(vertex.position, world_from_local);
// Drawn deferred, for raytracing, the quad stands before the prop and not
// amid it, where the copy that rays hit would keep it in the shade.
@if(DEFERRED_PREPASS)
    b.world += b.facing * abs(vertex.position.x) * length(world_from_local[1].xyz);
    out.world_position = vec4(b.world, 1.0);
    out.position = position_world_to_clip(b.world);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
    out.uv = vertex.uv;
    out.uv_b = vec2(b.view, b.yaw);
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
fn cut(in: VertexOutput) -> Texel {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    let texel = sample_sheet(in.uv, in.uv_b.x);
    if texel.albedo.a < 0.5 {
        discard;
    }
    return texel;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let texel = cut(in);
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(NORMAL_PREPASS)
    out.normal = vec4(turn(texel.normal, in.uv_b.y) * 0.5 + vec3(0.5), 1.0);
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
