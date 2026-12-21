//! Draws a model part into an imposter sheet: unlit colour, or the normal
//! in the model's own space. Each copy in the grid is turned a view's step
//! further, so the normal is turned back by the step of the cell the pixel
//! lies in.

import bevy_pbr::render::forward_io::VertexOutput;

struct Bake {
    color: vec4<f32>,
    // x: alpha cutoff, y: 0 colour or 1 normal, z: views.
    params: vec4<f32>,
    // xy: top-left of the grid in world X and Y, z: side of a cell,
    // w: columns.
    grid: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> bake: Bake;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var color_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var color_sampler: sampler;

const TAU: f32 = 6.28318530718;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    var color = bake.color;
@if(VERTEX_UVS_A)
    color *= textureSample(color_texture, color_sampler, in.uv);
@if(VERTEX_COLORS)
    color *= in.color;
    if color.a < bake.params.x {
        discard;
    }
    if bake.params.y < 0.5 {
        return vec4(color.rgb, 1.0);
    }
    let cell = floor(vec2(in.world_position.x - bake.grid.x, bake.grid.y - in.world_position.y) / bake.grid.z);
    let yaw = (cell.y * bake.grid.w + cell.x) * TAU / bake.params.z;
    let n = normalize(in.world_normal) * select(-1.0, 1.0, is_front);
    // Turn back by the copy's yaw: a turn of -yaw about Y.
    let c = cos(yaw);
    let s = sin(yaw);
    let local = vec3(n.x * c - n.z * s, n.y, n.x * s + n.z * c);
    return vec4(local * 0.5 + 0.5, 1.0);
}
