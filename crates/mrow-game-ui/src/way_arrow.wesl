//! The way arrow: a thick arrow lying on a tilted plane, turned to where the
//! way leads, drawn on the interface so the scene's blur does not touch it.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct WayArrow {
    // x: turn in radians, clockwise from straight ahead; y: opacity.
    look: vec4<f32>,
}

@group(1) @binding(0) var<uniform> arrow: WayArrow;

// How steeply the plane is seen, as sine and cosine, and from how far.
const DOWN: vec2<f32> = vec2(0.82, 0.57);
const FAR: f32 = 4.0;
const THICK: f32 = 0.16;
const EDGE: f32 = 0.07;

// Distance to the arrow's outline on the plane seen at `p`.
fn shape(p: vec2<f32>) -> f32 {
    let y = p.y * FAR / (FAR * DOWN.x - p.y * DOWN.y);
    let x = p.x * (FAR + y * DOWN.y) / FAR;
    let turn = vec2(sin(arrow.look.x), cos(arrow.look.x));
    let q = vec2(abs(x * turn.y - y * turn.x), x * turn.x + y * turn.y);
    let head = max(dot(q - vec2(0.0, 0.8), normalize(vec2(0.8, 0.62))), -q.y);
    let shaft = max(q.x - 0.25, abs(q.y + 0.32) - 0.36);
    return min(head, shaft);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv * 2.0 - 1.0) * vec2(1.0, -1.0);
    let soft = 3.0 / in.size.x;
    let top = shape(p - vec2(0.0, THICK * 0.5));
    var body = top;
    for (var step = 1; step <= 8; step++) {
        let rise = THICK * (0.5 - f32(step) / 8.0);
        body = min(body, shape(p - vec2(0.0, rise)));
    }
    let edge = 1.0 - smoothstep(EDGE, EDGE + soft, body);
    var color = vec3(0.015);
    color = mix(color, vec3(0.45, 0.1, 0.0), 1.0 - smoothstep(0.0, soft, body));
    color = mix(color, vec3(1.0, 0.36, 0.02), 1.0 - smoothstep(0.0, soft, top));
    return vec4(color, edge * arrow.look.y);
}
