//! Places each drop's quad in the box of air around the camera. A vertex's
//! position is the drop's place in the box (0 to 1) and its uv the corner.
//! Drops wrap around the box, fixed in the world, and each is stretched along
//! its motion past the camera: rain into streaks, snow hardly at all.

import bevy_pbr::render::mesh_view_bindings::view;

struct Rain {
    color: vec4<f32>,
    size: vec4<f32>,
    rain_fallen: vec4<f32>,
    snow_fallen: vec4<f32>,
    rain_past: vec4<f32>,
    snow_past: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rain: Rain;

struct Vertex {
    @location(0) place: vec3<f32>,
    @location(2) corner: vec2<f32>,
}

struct Drop {
    @builtin(position) position: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) snow: f32,
}

// Seconds of motion a streak shows.
const RAIN_SHUTTER: f32 = 0.022;
const SNOW_SHUTTER: f32 = 0.006;

@vertex
fn vertex(in: Vertex) -> Drop {
    var out: Drop;
    let pick = fract(in.place.x * 97.13 + in.place.z * 41.71);
    let kind = fract(in.place.y * 71.37 + in.place.x * 29.93);
    let snow = select(0.0, 1.0, kind < rain.size.w);
    let size = rain.size.xyz;
    let eye = view.world_position.xyz;

    let fallen = mix(rain.rain_fallen.xyz, rain.snow_fallen.xyz, snow);
    var place = (fract(in.place + (fallen - eye) / size) - 0.5) * size;
    let past = mix(rain.rain_past.xyz, rain.snow_past.xyz, snow);
    let away = length(place);
    let along = normalize(past);
    let across = normalize(cross(along, place / max(away, 0.01)) + vec3(1e-5, 0.0, 0.0));

    // Never thinner than about a pixel, but fainter instead.
    let least = away * 0.0011;
    let true_width = mix(0.009, 0.045, snow);
    let width = max(true_width, least);
    let stretch = length(past) * mix(RAIN_SHUTTER, SNOW_SHUTTER, snow);
    let long = max(min(stretch, 1.6), width);
    place += along * in.corner.y * long + across * in.corner.x * width;

    // Gone right in front of the lens and at the edge of the box.
    let edge = min(size.x, size.y) * 0.5;
    let near = smoothstep(0.8, 2.5, away);
    let far = 1.0 - smoothstep(edge * 0.75, edge * 1.5, away);
    out.alpha = mix(0.75, 0.95, snow) * near * far * sqrt(true_width / width)
        * rain.rain_fallen.w;
    out.corner = in.corner;
    out.snow = snow;
    out.position = view.clip_from_world * vec4(eye + place, 1.0);
    if pick >= rain.color.w {
        out.position = vec4(2.0, 2.0, 2.0, 1.0);
    }
    return out;
}

@fragment
fn fragment(in: Drop) -> @location(0) vec4<f32> {
    let streak = (1.0 - smoothstep(0.1, 0.5, abs(in.corner.x))) * (1.0 - smoothstep(0.2, 0.5, abs(in.corner.y)));
    let flake = 1.0 - smoothstep(0.2, 0.5, length(in.corner));
    let alpha = in.alpha * mix(streak, flake, in.snow);
    return vec4(rain.color.rgb * mix(1.0, 1.5, in.snow), alpha);
}
