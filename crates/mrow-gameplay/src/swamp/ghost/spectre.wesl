//! The ghost's body: light with a car's shape. It is as bright on screen at
//! any exposure, brightest along its outline, and dims what is behind it so
//! that the shape holds before fog, water and a day's sky alike.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_functions::get_local_from_world,
    mesh_view_bindings::{view, globals},
};

struct Spectre {
    // Its colour, and how far it has come, 0 to 1.
    light: vec4<f32>,
    // x: how bright it is, y: 1 for its lamps, z: how strong its outline is,
    // w: how much of what is behind it covers.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> spectre: Spectre;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var paint_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var paint_sampler: sampler;

fn hash(p: vec3<f32>) -> f32 {
    let q = bitcast<vec3<u32>>(vec3<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u) ^ (q.z * 2798796415u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let near = mix(
        mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x),
        u.y,
    );
    let far = mix(
        mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x),
        u.y,
    );
    return mix(near, far, u.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let shown = spectre.light.a;
    let hue = spectre.light.rgb;
    // It gathers out of shreds, and goes the same way.
    let shreds = noise(in.world_position.xyz * 5.0 + vec3(0.0, -globals.time, 0.0));
    let here = smoothstep(shreds - 0.15, shreds + 0.15, shown * 1.3 - 0.15);
    if here <= 0.01 {
        discard;
    }
    if spectre.look.y > 0.5 {
        let hot = mix(hue, vec3(1.0), 0.55) * 5.0 * spectre.look.x;
        return vec4(hot * here, here);
    }
    var paint = 0.3;
@if(VERTEX_UVS_A)
    paint = dot(textureSample(paint_texture, paint_sampler, in.uv).rgb, vec3(0.3, 0.55, 0.15));
    let to_eye = normalize(view.world_position.xyz - in.world_position.xyz);
    let n = normalize(in.world_normal);
    let rim = pow(1.0 - abs(dot(n, to_eye)), 2.0);
    // Light runs back over it, from nose to tail.
    var p = in.world_position.xyz;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    p = (get_local_from_world(in.instance_index) * vec4(p, 1.0)).xyz;
    let flow = smoothstep(0.5, 0.85, noise(p * vec3(3.0, 3.0, 1.3) - vec3(0.0, 0.0, globals.time * 2.2)));
    // What faces up stands out from the flanks, which gives it volume.
    let sky = 0.6 + 0.4 * n.y;
    let body = hue * (0.10 + 0.9 * paint) * sky + hue * 0.22 * flow;
    let edge = mix(hue, vec3(1.0), 0.35 * rim) * rim * spectre.look.z;
    let cover = clamp(spectre.look.w + 0.25 * rim, 0.0, 1.0);
    return vec4((body + edge) * spectre.look.x * here, cover * here);
}
