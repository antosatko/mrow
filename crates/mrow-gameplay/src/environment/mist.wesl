//! Mist over the water of the Spires. Each pixel's line of sight is cut to
//! the box of air the mist can be in and to what stands or floats behind it,
//! and walked in a few steps, each at its own offset so the steps do not
//! show. Banks lie low on the sea and drift; higher up, torn belts hang
//! where the noise is thick. Lamps and searchlights glow in it.

import bevy_pbr::render::{
    mesh_view_bindings::{view, globals},
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world},
    utils::interleaved_gradient_noise,
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Mist {
    // The middle of the Spires, and the way their road runs.
    place: vec4<f32>,
    // Colour, and how much there is.
    color: vec4<f32>,
    // The way to the sun, and how strongly it glows through.
    sun: vec4<f32>,
    // How many lamps and beams there are.
    lights: vec4<f32>,
    // Where each lamp is and how strong, and its colour.
    lamps: array<vec4<f32>, 40>,
    tints: array<vec4<f32>, 40>,
    // Where each beam starts and its length, its way and the cosine of half
    // its angle, and its colour.
    beams: array<vec4<f32>, 4>,
    ways: array<vec4<f32>, 4>,
    shades: array<vec4<f32>, 4>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> mist: Mist;

const WATER: f32 = -6.0;
const STEPS: i32 = 16;
// The box the mist is in: half its width and length, and its height.
const REACH: vec2<f32> = vec2(620.0, 1060.0);
const TOP: f32 = 76.0;

fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
        u.y,
    );
}

fn value_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p.y);
    let f = p.y - i;
    return mix(
        value_noise(p.xz + i * vec2(37.0, 17.0)),
        value_noise(p.xz + (i + 1.0) * vec2(37.0, 17.0)),
        f * f * (3.0 - 2.0 * f),
    );
}

// A direction or place across the land in the frame of the Spires.
fn turned(way: vec2<f32>) -> vec2<f32> {
    let ahead = mist.place.zw;
    return vec2(way.x * ahead.y - way.y * ahead.x, dot(way, ahead));
}

// How much of the mist there is at `p`: it thins out at the edges of the Spires.
fn inside(p: vec2<f32>) -> f32 {
    let at = abs(turned(p - mist.place.xy));
    return smoothstep(REACH.x, REACH.x - 170.0, at.x) * smoothstep(REACH.y, REACH.y - 220.0, at.y);
}

// How thick the mist is at `p`, per metre.
fn thickness(p: vec3<f32>) -> f32 {
    let t = globals.time;
    let h = max(p.y - WATER, 0.0);
    let q = vec3(p.x + t * 1.4, p.y * 1.5, p.z + t * 0.6);
    let bank = value_noise3(q / 74.0) * 0.65 + value_noise3(q / 27.0) * 0.35;
    let low = exp(-h / 9.0) * smoothstep(0.30, 0.72, bank);
    let patch_ = value_noise(p.xz / 150.0 + t * 0.004) * 0.55 + bank * 0.45;
    let level = (h - 34.0 - 18.0 * value_noise(p.xz / 210.0)) / 9.0;
    let belt = smoothstep(0.52, 0.80, patch_) * exp(-level * level);
    return (low * 0.0125 + belt * 0.0150) * inside(p.xz);
}

// What lamp `i` lights up of the mist on the way along `ray` from `start` to
// `end`: the sum of its light over that way, and a spark where the lamp itself
// is, never too small to see. Lamps out of the mist light none of it.
fn lamplight(i: i32, eye: vec3<f32>, ray: vec3<f32>, start: f32, end: f32, passed: f32) -> vec3<f32> {
    let lamp = mist.lamps[i];
    let within = inside(lamp.xz);
    if within <= 0.0 {
        return vec3(0.0);
    }
    let to = lamp.xyz - eye;
    let along = dot(to, ray);
    let off2 = max(dot(to, to) - along * along, 0.0);
    let h = sqrt(off2 + 0.5);
    let air = (atan((end - along) / h) - atan((start - along) / h)) / h;
    let size = 0.12 + 0.0016 * max(along, 0.0);
    let seen = select(0.0, 1.0, along > 0.0 && along < end + 0.4);
    let spark = exp(-off2 / (size * size)) * seen * 0.6;
    let thinned = exp(-passed * clamp(along / end, 0.0, 1.0));
    return mist.tints[i].rgb * lamp.w * within * (air * 0.02 + spark) * thinned;
}

fn in_beam(i: i32, p: vec3<f32>) -> bool {
    let away = p - mist.beams[i].xyz;
    return dot(away, mist.ways[i].xyz) > length(away) * mist.ways[i].w;
}

// What beam `i` lights up of the mist on the way along `ray` from `from_` to `end`.
fn beamlight(i: i32, eye: vec3<f32>, ray: vec3<f32>, from_: f32, end: f32, passed: f32, offset: f32) -> vec3<f32> {
    let start = mist.beams[i].xyz;
    let reach = mist.beams[i].w;
    let way = mist.ways[i].xyz;
    let edge = mist.ways[i].w;
    let off = eye - start;
    let near = -dot(off, ray);
    let half2 = reach * reach - (dot(off, off) - near * near);
    if half2 <= 0.0 {
        return vec3(0.0);
    }
    let lo = max(near - sqrt(half2), from_);
    let hi = min(near + sqrt(half2), end);
    if hi <= lo {
        return vec3(0.0);
    }
    // Where the ray crosses the cone, one of the stretches between is inside.
    let e2 = edge * edge;
    let rv = dot(ray, way);
    let fv = dot(off, way);
    let a = rv * rv - e2;
    let b = rv * fv - e2 * dot(off, ray);
    let c = fv * fv - e2 * dot(off, off);
    let root2 = b * b - a * c;
    var first = lo;
    var last = lo;
    if root2 > 0.0 && abs(a) > 1e-7 {
        let r0 = (-b - sqrt(root2)) / a;
        let r1 = (-b + sqrt(root2)) / a;
        first = clamp(min(r0, r1), lo, hi);
        last = clamp(max(r0, r1), lo, hi);
    }
    var bounds = vec2(0.0);
    if in_beam(i, eye + ray * mix(first, last, 0.5)) {
        bounds = vec2(first, last);
    } else if in_beam(i, eye + ray * mix(lo, first, 0.5)) {
        bounds = vec2(lo, first);
    } else if in_beam(i, eye + ray * mix(last, hi, 0.5)) {
        bounds = vec2(last, hi);
    }
    let step = (bounds.y - bounds.x) / 6.0;
    if step <= 0.0 {
        return vec3(0.0);
    }
    var light = 0.0;
    for (var n = 0; n < 6; n++) {
        let p = eye + ray * (bounds.x + (f32(n) + offset) * step);
        let away = p - start;
        let far = length(away);
        // Full in the middle, soft at the edge.
        let middle = clamp((dot(away, way) / max(far, 0.01) - edge) / (1.0 - edge), 0.0, 1.0);
        let left = max(1.0 - far / reach, 0.0);
        light += middle * (0.5 * inside(p.xz) + thickness(p) * 45.0) * left / (1.0 + far / 45.0);
    }
    // Mist scatters most of it onward, toward who looks into the beam.
    let into = max(-rv, 0.0);
    let onward = 0.7 + 2.0 * into * into * into * into;
    let thinned = exp(-passed * bounds.x / max(end, 0.01));
    return mist.shades[i].rgb * light * step * onward * thinned * 0.32;
}

@vertex
fn vertex(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    // Right at the near plane, in front of everything.
    return vec4(position.xy, 1.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    var behind = 0.0;
@if(DEPTH_PREPASS)
    behind = prepass_depth(position, 0u);
    let ndc = frag_coord_to_ndc(position).xy;
    let eye = view.world_position.xyz;
    // The sky is as far as can be.
    let to = position_ndc_to_world(vec3(ndc, max(behind, 1e-5))) - eye;
    let ray = normalize(to);
    var end = select(length(to), 4000.0, behind <= 1e-5);
    var start = 0.0;

    // Cut to the box, whose floor is the sea.
    let place = turned(eye.xz - mist.place.xy);
    let along = turned(ray.xz);
    let low = vec3(-REACH.x, WATER, -REACH.y);
    let high = vec3(REACH.x, TOP, REACH.y);
    let o = vec3(place.x, eye.y, place.y);
    let way = vec3(along.x, ray.y, along.y);
    let safe = select(way, vec3(1e-5), abs(way) < vec3(1e-5));
    let a = (low - o) / safe;
    let b = (high - o) / safe;
    let first = min(a, b);
    let last = max(a, b);
    start = max(start, max(first.x, max(first.y, first.z)));
    end = min(end, min(last.x, min(last.y, last.z)));
    if end <= start || mist.color.a <= 0.0 {
        discard;
    }

    var frame = 0u;
@if(TEMPORAL_JITTER)
    frame = globals.frame_count;
    let offset = interleaved_gradient_noise(position.xy, frame);
    // Closer steps near the eye, where the banks are seen in detail.
    var passed = 0.0;
    var before = start;
    for (var i = 0; i < STEPS; i++) {
        let share = f32(i + 1) / f32(STEPS);
        let next = start + (end - start) * share * mix(share, 1.0, 0.4);
        let at = mix(before, next, offset);
        passed += thickness(eye + ray * at) * smoothstep(12.0, 95.0, at) * (next - before);
        before = next;
    }
    let sun = max(dot(ray, mist.sun.xyz), 0.0);
    let color = mist.color.rgb + vec3(0.55, 0.42, 0.26) * pow(sun, 6.0) * 0.5 * mist.sun.w;
    let veil = (1.0 - exp(-passed)) * mist.color.a;
    var glow = vec3(0.0);
    for (var i = 0; i < i32(mist.lights.x); i++) {
        glow += lamplight(i, eye, ray, start, end, passed);
    }
    for (var i = 0; i < i32(mist.lights.y); i++) {
        glow += beamlight(i, eye, ray, start, end, passed, offset);
    }
    return vec4(color * veil + glow, veil);
}
