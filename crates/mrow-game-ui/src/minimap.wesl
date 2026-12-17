//! The race minimap: the land around the car seen from above, its heading
//! up, with the course, the rivals, the next gate and the car on top.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Minimap {
    // xy: the car on the picture, in its UV; zw: the car's forward on it,
    // as long as the map's radius.
    place: vec4<f32>,
    // The next gate (xy, the map's radius is 1), whether there is one, and
    // whether the picture is drawn yet.
    gate: vec4<f32>,
    // Points of the course and rivals used.
    counts: vec4<f32>,
    // Two points each, x right and y up.
    line: array<vec4<f32>, 32>,
    rivals: array<vec4<f32>, 4>,
}

@group(1) @binding(0) var<uniform> map: Minimap;
@group(1) @binding(1) var land: texture_2d<f32>;
@group(1) @binding(2) var land_sampler: sampler;

fn pair(packed: vec4<f32>, second: bool) -> vec2<f32> {
    return select(packed.xy, packed.zw, second);
}

fn to_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return distance(p, a + ab * t);
}

// A dot with a dark edge over `under`.
fn dot_over(under: vec3<f32>, off: f32, radius: f32, color: vec3<f32>, soft: f32) -> vec3<f32> {
    let edge = mix(under, vec3(0.02), 1.0 - smoothstep(radius + 0.025, radius + 0.025 + soft, off));
    return mix(edge, color, 1.0 - smoothstep(radius, radius + soft, off));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv * 2.0 - 1.0) * vec2(1.0, -1.0);
    let off = length(p);
    let soft = 2.0 / in.size.x;
    let inside = 1.0 - smoothstep(1.0 - soft * 1.5, 1.0, off);
    let forward = map.place.zw;
    let right = vec2(-forward.y, forward.x);
    let uv = map.place.xy + right * p.x + forward * p.y;
    let drawn = textureSampleLevel(land, land_sampler, uv, 0.0).rgb * 0.8;
    var color = mix(vec3(0.05, 0.07, 0.08), drawn, map.gate.w);

    let points = i32(map.counts.x);
    var near = 10.0;
    for (var i = 1; i < points; i++) {
        let a = pair(map.line[(i - 1) / 2], (i - 1) % 2 == 1);
        let b = pair(map.line[i / 2], i % 2 == 1);
        near = min(near, to_segment(p, a, b));
    }
    color = mix(color, vec3(0.02), 0.8 * (1.0 - smoothstep(0.045, 0.045 + soft, near)));
    color = mix(color, vec3(0.85, 0.86, 0.82), 1.0 - smoothstep(0.026, 0.026 + soft, near));

    for (var i = 0; i < i32(map.counts.y); i++) {
        let rival = pair(map.rivals[i / 2], i % 2 == 1);
        color = dot_over(color, distance(p, rival), 0.05, vec3(0.8, 0.07, 0.05), soft);
    }
    if map.gate.z > 0.5 {
        // Out of reach, it waits at the rim in its direction.
        let gate = map.gate.xy * min(1.0, 0.89 / max(length(map.gate.xy), 1e-4));
        color = dot_over(color, distance(p, gate), 0.075, vec3(1.0, 0.36, 0.02), soft);
    }

    // The car: a notched arrowhead, always pointing up.
    let side = abs(p.x);
    let body = max(p.y + side * 2.0 - 0.1, -(p.y + 0.09) + side * -0.6);
    color = mix(color, vec3(0.02), 1.0 - smoothstep(0.03, 0.03 + soft, body));
    color = mix(color, vec3(1.0), 1.0 - smoothstep(0.0, soft, body));

    let rim = smoothstep(0.965 - soft, 0.965, off);
    color = mix(color, vec3(0.02, 0.03, 0.035), rim);
    return vec4(color, inside * 0.92);
}
