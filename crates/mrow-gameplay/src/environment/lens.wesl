//! Raindrops on the lens. Two sizes of still drops swell up and dry away in
//! the cells of a grid, and a few large ones run down the glass. Each bends
//! the picture like a small lens. Drops stay out of the middle of the
//! screen, where the player aims.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct WetLens {
    // x: how wet, 0 to 1; y: seconds; z: how strongly drops show.
    lens: vec4<f32>,
}

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@group(0) @binding(2) var<uniform> settings: WetLens;

fn hash(p: vec2<f32>) -> vec3<f32> {
    var q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
}

// How a drop at `offset` from its centre bends the picture there.
fn bend(offset: vec2<f32>, radius: f32) -> vec2<f32> {
    let inside = 1.0 - smoothstep(radius * 0.7, radius, length(offset));
    return -offset * inside;
}

// Cycles are 1/`period` Hz with whole numbers of them in 600 s.
fn still_drops(p: vec2<f32>, cells: f32, wet: f32, time: f32, period: f32) -> vec2<f32> {
    let q = p * cells;
    let cell = floor(q);
    let random = hash(cell);
    let turn = time / period + random.z;
    let life = fract(turn);
    // A new place every time round.
    let place = hash(cell + floor(turn) * 7.0);
    let present = select(0.0, 1.0, place.z < wet * 0.45);
    let swell = smoothstep(0.0, 0.04, life) * (1.0 - smoothstep(0.35, 1.0, life));
    let radius = (0.1 + 0.2 * place.x) * swell;
    let center = 0.35 + 0.3 * place.xy;
    return bend(fract(q) - center, max(radius, 0.001)) * present / cells;
}

fn running_drops(p: vec2<f32>, wet: f32, time: f32) -> vec2<f32> {
    let grid = vec2(9.0, 1.6);
    let column = floor(p.x * grid.x);
    let random = hash(vec2(column, 3.0));
    let speed = 0.12 + 0.2 * random.x;
    let q = vec2(p.x * grid.x, p.y * grid.y - time * speed + random.y);
    let cell = floor(q);
    let drop = hash(cell + 11.0);
    let present = select(0.0, 1.0, drop.z < wet * 0.4);
    // Round on the screen though the cells are tall.
    let sway = sin(p.y * 14.0 + drop.x * 6.0) * 0.08;
    let offset = (fract(q) - vec2(0.5 + sway, 0.5)) / grid;
    return bend(offset, 0.011 + 0.008 * drop.x) * present;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(screen));
    let aspect = size.x / size.y;
    let p = vec2(in.uv.x * aspect, in.uv.y);
    let time = settings.lens.y;
    let aimed = length((in.uv - 0.5) * vec2(aspect, 1.0));
    let strength = settings.lens.z;
    // Fewer drops, too, where they show less.
    let wet = settings.lens.x * smoothstep(0.12, 0.5, aimed) * sqrt(strength);

    var offset = still_drops(p, 14.0, wet, time, 4.0);
    offset += still_drops(p + 3.7, 30.0, wet, time, 3.0);
    offset += running_drops(p, wet, time);
    // Strong enough to turn the picture over inside a drop, as real ones do.
    let uv = clamp(in.uv + offset * vec2(1.0 / aspect, 1.0) * 3.5 * strength, vec2(0.001), vec2(0.999));
    let edge = min(length(offset) * 14.0, 0.18) * strength;
    var color = textureSampleLevel(screen, screen_sampler, uv, 0.0);
    if edge > 0.0 {
        // Drops shrink the picture, so smooth what they show.
        let reach = 1.6 / size;
        for (var i = 0; i < 4; i++) {
            let corner = vec2(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
            color += textureSampleLevel(screen, screen_sampler, uv + corner * reach, 0.0);
        }
        color /= 5.0;
    }
    return vec4(color.rgb * (1.0 - edge), color.a);
}
