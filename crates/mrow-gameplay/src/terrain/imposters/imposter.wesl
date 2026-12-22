//! An imposter in the main pass: the quad turns about the prop's upright
//! axis to face the camera, picks the two baked views nearest the side the
//! camera sees, cross-fades them, cuts the silhouette out and lights the
//! baked colour with the baked normal turned to the prop's yaw.
//! `imposter_prepass.wesl` repeats `billboard`, `sample_sheet` and `turn`.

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
    // Views, columns, rows, and the variant's layer.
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
    // Level, from the prop towards the viewer.
    facing: vec3<f32>,
    // Which baked view the viewer sees, fractional, and the prop's yaw.
    view: f32,
    yaw: f32,
}

// Places a quad corner (`local` in the mesh) on the plane through the prop's
// origin that faces the viewer: the camera, or for a shadow cascade, the
// light it looks along.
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
    // In the model's own space.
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

// Turns a model-space normal by the prop's yaw.
fn turn(n: vec3<f32>, yaw: f32) -> vec3<f32> {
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
    let b = billboard(vertex.position, world_from_local);
    out.world_position = vec4(b.world, 1.0);
    out.position = position_world_to_clip(b.world);
    out.world_normal = b.facing;
    out.uv = vertex.uv;
    out.uv_b = vec2(b.view, b.yaw);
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
    let texel = sample_sheet(in.uv, in.uv_b.x);
    if texel.albedo.a < 0.5 {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let n = turn(texel.normal, in.uv_b.y);
    pbr_input.material.base_color = vec4(texel.albedo.rgb, 1.0);
    pbr_input.world_normal = n;
    pbr_input.N = n;
@if(PREPASS_PIPELINE)
    return deferred_output(in, pbr_input);
@else {
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
}
