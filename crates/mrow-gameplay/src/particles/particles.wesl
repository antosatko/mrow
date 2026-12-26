//! Places and shades each particle by its look (`particles.rs`). Puffs carry
//! light baked from six sides (`tools/pack_effects.py`), which is mixed here
//! by where the sun stands; fire and explosions are flipbooks; flares, beams,
//! sparks, rings and drops are drawn from noise. The colour is premultiplied:
//! what glows adds light without covering anything.

import package::environment::mist_air::mist_before;
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::{get_cascade_index, world_to_directional_light_local},
    shadow_sampling::sample_shadow_map_hardware,
    view_transformations::{position_world_to_clip, depth_ndc_to_view_z},
};
@if(DISTANCE_FOG)
import bevy_pbr::render::mesh_view_bindings::fog;
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

const PUFF: i32 = 0;
const BLAST: i32 = 1;
const FIRE: i32 = 2;
const FLAME: i32 = 3;
const SPARK: i32 = 4;
const FLASH: i32 = 5;
const BEAM: i32 = 6;
const RING: i32 = 7;
const DROPS: i32 = 8;
const SPRAY: i32 = 9;
const GLINT: i32 = 10;
const MIRROR: i32 = 11;
const GLOW: i32 = 12;

struct Particle {
    // Middle, and radius.
    place: vec4<f32>,
    // Its axis, and how far it has turned.
    axis: vec4<f32>,
    // Colour, and how thick it is.
    tint: vec4<f32>,
    // Look, share of its life, seed, and glow.
    look: vec4<f32>,
}

struct Light {
    sun: vec4<f32>,
    sunlight: vec4<f32>,
    sky: vec4<f32>,
    flares: array<vec4<f32>, 8>,
    shines: array<vec4<f32>, 8>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<storage, read> particles: array<Particle>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> light: Light;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var fire: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var smooth_: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var sides: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var ends: texture_2d<f32>;

struct Corner {
    @builtin(position) position: vec4<f32>,
    // -1 to 1, up and to the right.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>,
    @location(2) @interpolate(flat) look: vec4<f32>,
    // The way to the sun as the sprite is turned, z toward the eye; radius.
    @location(3) @interpolate(flat) sun: vec4<f32>,
    // Light of the flares.
    @location(4) @interpolate(flat) shine: vec3<f32>,
    @location(5) world: vec3<f32>,
    // The mist before it, and how much of it that hides.
    @location(6) mist: vec4<f32>,
}

// Sunlight where the pixel is.
var<private> sunshine: vec3<f32>;

// Whether the sun reaches `at`, by one look at its shadow map.
fn sunlit(at: vec3<f32>, view_z: f32) -> f32 {
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let sun = &lights.directional_lights[i];
        if dot((*sun).direction_to_light, light.sun.xyz) < 0.99
            || ((*sun).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
            continue;
        }
        let cascade = get_cascade_index(i, view_z);
        if cascade >= (*sun).num_cascades {
            return 1.0;
        }
        let place = world_to_directional_light_local(i, cascade, vec4(at + light.sun.xyz * 0.1, 1.0));
        if place.w == 0.0 {
            return 1.0;
        }
        return sample_shadow_map_hardware(place.xy, place.z, i32((*sun).depth_texture_base_index + cascade));
    }
    return 1.0;
}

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

@vertex
fn vertex(@location(0) position: vec3<f32>) -> Corner {
    var out: Corner;
    let index = u32(position.x + 0.5);
    if index >= u32(light.sun.w) {
        return out;
    }
    let particle = particles[index];
    let look = i32(particle.look.x);
    let middle = particle.place.xyz;
    let size = particle.place.w;
    let axis = particle.axis.xyz;
    let long = length(axis);
    let eye = view.world_position.xyz;
    let toward = normalize(eye - middle);

    // Half of the puffs and fires are mirrored.
    let mirror = select(-1.0, 1.0, fract(particle.look.z * 7.0) < 0.5);
    var corner = position.yz;
    var right = view.world_from_view[0].xyz;
    var up = view.world_from_view[1].xyz;
    var world: vec3<f32>;
    var glow = 1.0;
    if look == MIRROR {
        // Lies on the water where the eye sees the mirrored light. The ground
        // hides it wherever there is no water over it.
        let over = eye.y - particle.look.z;
        let high = middle.y - particle.look.z;
        if over < 0.1 || high < 0.0 {
            return out;
        }
        let share = over / (over + high);
        let there = vec3(mix(eye.xz, middle.xz, share), particle.look.z + 0.03).xzy;
        let off = there - eye;
        let away = length(off);
        let slant = max(over / away, 0.04);
        let onward = normalize(vec3(off.x, 0.0, off.z) + vec3(1e-4, 0.0, 0.0));
        let wide = max(size * share, away * 0.003);
        right = vec3(-onward.z, 0.0, onward.x);
        // Ripples draw it out toward the eye.
        up = onward * min(1.0 / slant, 14.0) * 1.9;
        world = there + (right * corner.x + up * corner.y) * wide;
        glow = size * share / wide * (0.12 + 0.88 * pow(1.0 - slant, 3.0));
    } else if look == RING {
        let normal = select(vec3(0.0, 1.0, 0.0), axis / max(long, 1e-4), long > 0.0);
        right = normalize(cross(normal, select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(normal.z) > 0.9)));
        up = cross(normal, right);
        world = middle + (right * corner.x + up * corner.y) * size;
    } else if long > 0.0 {
        // Turned about its axis to the eye. The two ends of a long beam
        // face it each on their own.
        let end = middle + axis * corner.y;
        up = axis / long;
        let across = cross(up, normalize(eye - end));
        right = across / max(length(across), 1e-3);
        world = end + right * corner.x * size;
        if look == SPARK || look == BEAM {
            // Never thinner than a pixel or so.
            let least = distance(eye, end) * 0.0008;
            world = end + right * corner.x * max(size, least);
        }
    } else {
        var angle = particle.axis.w;
        if look == BLAST {
            // It rose as it burned: near enough upright.
            angle = (fract(angle) - 0.5) * 0.9;
        }
        let c = cos(angle);
        let s = sin(angle);
        let turned_right = right * c + up * s;
        up = up * c - right * s;
        right = turned_right;
        world = middle + (right * corner.x + up * corner.y) * size;
        if look == GLINT {
            // Far ones stay a pixel or two wide, and dim instead.
            let least = max(size, distance(eye, middle) * 0.0045);
            world = middle + (right * corner.x + up * corner.y) * least;
            glow = size / least;
        }
    }
    out.position = position_world_to_clip(world);
    out.world = world;
    out.at = vec2(corner.x * mirror, corner.y);
    out.tint = particle.tint;
    out.look = particle.look * vec4(1.0, 1.0, 1.0, glow);
    let sun = light.sun.xyz;
    out.sun = vec4(dot(right, sun) * mirror, dot(up, sun), dot(toward, sun), size);
    var shine = vec3(0.0);
    for (var i = 0; i < i32(light.sky.w); i++) {
        let flare = light.flares[i];
        let away = distance(flare.xyz, middle) / flare.w;
        let near = max(1.0 - away, 0.0);
        shine += light.shines[i].rgb * near * near / (1.0 + 60.0 * away * away) * 5.0;
    }
    out.shine = shine;
    let to = world - eye;
    let far = max(length(to), 1e-3);
    out.mist = mist_before(eye, to / far, far, 0.5, 0.0);
    return out;
}

// Where frame `frame` of `grid` frames is, in a sheet part at `corner` that
// is `span` big.
fn frame_at(at: vec2<f32>, frame: f32, grid: vec2<f32>, corner: vec2<f32>, span: vec2<f32>) -> vec2<f32> {
    let cell = vec2(frame % grid.x, floor(frame / grid.x));
    let within = clamp(vec2(at.x, -at.y) * 0.5 + 0.5, vec2(0.012), vec2(0.988));
    return corner + (cell + within) / grid * span;
}

fn flip(at: vec2<f32>, frame: f32, last: f32, grid: vec2<f32>, corner: vec2<f32>, span: vec2<f32>) -> vec4<f32> {
    let now = floor(frame);
    let a = textureSampleLevel(fire, smooth_, frame_at(at, min(now, last), grid, corner, span), 0.0);
    let b = textureSampleLevel(fire, smooth_, frame_at(at, min(now + 1.0, last), grid, corner, span), 0.0);
    // Mixed by weight, so that edges keep their colour.
    let share = frame - now;
    let alpha = mix(a.a, b.a, share);
    let color = mix(a.rgb * a.a, b.rgb * b.a, share) / max(alpha, 1e-3);
    return vec4(color, alpha);
}

// Light that comes from no way in particular.
fn plain_light(in: Corner) -> vec3<f32> {
    return light.sky.rgb + sunshine * 0.45 + in.shine;
}

fn puff(in: Corner, water: bool) -> vec4<f32> {
    let t = in.look.y;
    let seed = in.look.z;
    let first = select(0.0, 32.0, seed > 0.5);
    let frame = t * 30.99;
    let whole = floor(frame);
    let here = frame_at(in.at, first + whole, vec2(8.0), vec2(0.0), vec2(1.0));
    let next = frame_at(in.at, first + min(whole + 1.0, 31.0), vec2(8.0), vec2(0.0), vec2(1.0));
    let share = frame - whole;
    let side = mix(textureSampleLevel(sides, smooth_, here, 0.0), textureSampleLevel(sides, smooth_, next, 0.0), share);
    let end = mix(textureSampleLevel(ends, smooth_, here, 0.0), textureSampleLevel(ends, smooth_, next, 0.0), share);
    let sun = in.sun.xyz;
    let facing = sun * sun;
    var lit = facing.x * select(side.g, side.r, sun.x > 0.0)
        + facing.y * select(side.a, side.b, sun.y > 0.0)
        + facing.z * select(end.g, end.r, sun.z > 0.0);
    // Thin smoke before the sun lights up.
    let through = max(-sun.z, 0.0);
    let onward = 1.0 + 2.2 * through * through * through * through * (1.0 - end.b * 0.6);
    let below = light.sky.rgb * 0.35 + sunshine * 0.10;
    var around = light.sky.rgb * (side.b * 0.6 + (side.r + side.g) * 0.15 + end.r * 0.25) + below * side.a * 0.5;
    // Drops pass light on, so that spray has no dark side; those flung out of
    // the puff have no light baked for them.
    if water {
        let within = smoothstep(0.05, 0.45, end.b);
        lit = mix(0.62, max(lit, 0.4), within);
        around = mix(light.sky.rgb * 0.8, around, within);
    }
    let bright = select(1.0, 1.35, water);
    let color = in.tint.rgb * bright * (sunshine * lit * onward + around + in.shine * (0.4 + 0.6 * end.r));
    let shown = smoothstep(0.0, 0.05, t) * (1.0 - t * t);
    var cover = end.b;
    if water {
        // A sheet at first, torn into ever finer drops.
        let grain = value_noise(in.at * 7.0 + seed * 90.0) * 0.45
            + value_noise(in.at * 17.0 + seed * 50.0) * 0.35
            + value_noise(in.at * 39.0) * 0.20;
        let cut = mix(0.36, 0.95, t * t);
        cover = smoothstep(cut, cut + 0.22, end.b * 0.55 + grain * 0.95);
    }
    let alpha = cover * in.tint.a * shown;
    return vec4(color * alpha, alpha);
}

fn blast(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let corner = vec2(select(0.0, 0.5, in.look.z > 0.55), 0.0);
    // Quick at first.
    let frame = 24.0 * (1.0 - (1.0 - t) * (1.0 - t));
    let sheet = flip(in.at, frame, 24.0, vec2(5.0), corner, vec2(0.5));
    let c = sheet.rgb;
    let most = max(c.r, max(c.g, c.b));
    let burning = clamp((most - min(c.r, min(c.g, c.b))) * 2.4 + smoothstep(0.45, 0.9, most) - 0.03, 0.0, 1.0);
    let alpha = sheet.a * in.tint.a * (1.0 - smoothstep(0.8, 1.0, t));
    let up = 0.65 + 0.35 * (in.at.x * in.sun.x + in.at.y * in.sun.y);
    let smoke = (c * 1.6 + 0.035) * in.tint.rgb * (light.sky.rgb + sunshine * up + in.shine * 0.5) * 1.6;
    let fire_ = c * c * in.look.w + c * burning * 0.8;
    return vec4((mix(smoke, vec3(0.0), burning) + fire_ * burning) * alpha, alpha * mix(1.0, 0.85, burning));
}

fn burning_gas(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let frame = (in.look.z * 64.0 + t * 14.0) % 63.0;
    let sheet = flip(in.at, frame, 63.0, vec2(8.0), vec2(0.0, 0.5), vec2(0.5));
    // It burns away from its edges inward.
    let left = smoothstep(t * 0.9, t * 0.9 + 0.35, sheet.a);
    let hot = sheet.rgb * mix(vec3(1.0), vec3(1.0, 0.55, 0.30), t);
    let light_ = hot * hot * in.tint.rgb * in.look.w * left * (1.0 - t);
    let alpha = left * in.tint.a * (1.0 - t) * 0.6;
    return vec4(light_, alpha);
}

fn flame(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let frame = (in.look.z * 32.0 + t * 24.0) % 31.0;
    let sheet = flip(in.at, frame, 31.0, vec2(8.0, 4.0), vec2(0.5), vec2(0.5));
    let shown = smoothstep(0.0, 0.2, t) * smoothstep(1.0, 0.7, t);
    let alpha = sheet.a * in.tint.a * shown * smoothstep(-1.0, -0.6, in.at.y);
    let light_ = (sheet.rgb * sheet.rgb * in.look.w + sheet.rgb * 0.5) * in.tint.rgb;
    return vec4(light_ * alpha, alpha * 0.55);
}

fn spark(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let across = exp(-in.at.x * in.at.x * 5.0);
    let along = smoothstep(-1.0, 0.75, in.at.y) * smoothstep(1.0, 0.8, in.at.y);
    let cooling = mix(vec3(1.0, 0.92, 0.75), vec3(1.0, 0.35, 0.08), smoothstep(0.0, 0.7, t));
    let twinkle = 0.7 + 0.6 * hash(vec2(in.look.z * 977.0, floor(globals.time * 40.0)));
    return vec4(cooling * in.tint.rgb * in.look.w * across * along * (1.0 - t * t) * twinkle, 0.0);
}

fn flash(in: Corner) -> vec4<f32> {
    let r = length(in.at);
    let angle = atan2(in.at.y, in.at.x);
    let seed = in.look.z * 91.0;
    let rays = pow(value_noise(vec2(angle * 2.5 + 20.0, seed)), 3.0) + 0.6 * pow(value_noise(vec2(angle * 7.0 + 60.0, seed + 9.0)), 4.0);
    let edge = max(1.0 - r, 0.0);
    let core = exp(-r * r * 26.0) * 1.6;
    let halo = exp(-r * 4.2) * 0.35;
    let shown = (core + halo + rays * exp(-r * 4.5) * 1.3) * edge;
    let left = 1.0 - in.look.y;
    let white = mix(in.tint.rgb, vec3(1.0), clamp(core * 0.6, 0.0, 1.0));
    return vec4(white * shown * in.look.w * left * left, 0.0);
}

fn beam(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let run = in.at.y * 9.0 + in.look.z * 50.0;
    let sway = (value_noise(vec2(run, globals.time * 9.0)) - 0.5) * 0.35 * t;
    let x = in.at.x + sway;
    let left = 1.0 - t;
    let core = exp(-x * x * mix(90.0, 260.0, t)) * left * left * left;
    let torn = mix(1.0, smoothstep(0.35, 0.8, value_noise(vec2(run * 6.0, in.look.z * 9.0 + t * 2.0))), t);
    let halo = exp(-x * x * 9.0) * left * left * 0.30 * torn;
    let tip = smoothstep(1.0, 0.97, abs(in.at.y));
    return vec4((vec3(1.0) * core + in.tint.rgb * halo) * in.look.w * tip * smoothstep(1.0, 0.7, abs(in.at.x)), 0.0);
}

fn ring(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let r = length(in.at);
    let angle = atan2(in.at.y, in.at.x);
    let ragged = value_noise(vec2(angle * 3.0 + 30.0, in.look.z * 40.0)) * 0.16 + value_noise(vec2(angle * 11.0 + 70.0, in.look.z * 40.0)) * 0.08;
    let place = r + ragged;
    let wide = mix(0.30, 0.10, t);
    let band = smoothstep(0.95 - wide, 0.93, place) * smoothstep(1.0, 0.95, place);
    let torn = smoothstep(t * 0.8, t * 0.8 + 0.4, value_noise(in.at * 9.0 + in.look.z * 70.0) * 0.6 + value_noise(in.at * 23.0) * 0.4 + 0.2);
    let alpha = band * torn * in.tint.a * (1.0 - t);
    return vec4(in.tint.rgb * (plain_light(in) + in.look.w) * alpha, alpha);
}

// A point of light in its halo, or the mist lit up about one.
fn glint(in: Corner) -> vec4<f32> {
    let r2 = dot(in.at, in.at);
    let edge = max(1.0 - r2, 0.0);
    var air = 0.0;
@if(DISTANCE_FOG) {
    air = clamp(fog.be.x * 220.0, 0.0, 1.5);
}
    let rise = in.world.y - in.look.z;
    let halo = exp(-r2 * 4.0) * edge * edge * smoothstep(0.0, 2.2, rise);
    // A small hot heart in a faint halo.
    let heart = exp(-r2 * 420.0);
    let light_ = heart * 8.0 + exp(-r2 * 90.0) * 0.5 + exp(-r2 * 12.0) * edge * (0.03 + 0.05 * air);
    let white = mix(in.tint.rgb, vec3(1.0, 0.97, 0.85), heart * 0.75 * in.tint.a);
    return vec4(white * in.look.w * mix(halo * air, light_, in.tint.a), 0.0);
}

// A light in water that is never quite still.
fn mirrored(in: Corner) -> vec4<f32> {
    let time = globals.time;
    let sway = value_noise(vec2(in.at.y * 3.0 + in.world.x * 1.7, time * 1.3 + in.world.z)) - 0.5;
    let x = in.at.x + sway * 0.45 * (0.35 + abs(in.at.y));
    let bands = value_noise(vec2(in.at.y * 11.0 - time * 1.3, in.world.x * 0.9 + time * 0.5));
    let along = exp(-in.at.y * in.at.y * 3.2) * (1.0 - in.at.y * in.at.y);
    let edge = max(1.0 - in.at.x * in.at.x, 0.0);
    let shown = (exp(-x * x * 30.0) * 1.1 * smoothstep(0.15, 0.7, bands) + exp(-x * x * 7.0) * 0.10) * along * edge;
    return vec4(in.tint.rgb * in.look.w * shown, 0.0);
}

// What a beam lights up on its way.
fn glowing(in: Corner) -> vec4<f32> {
    let r2 = dot(in.at, in.at);
    let edge = max(1.0 - r2, 0.0);
    let shown = 4.0 * in.look.y * (1.0 - in.look.y);
    return vec4(in.tint.rgb * in.look.w * exp(-r2 * 3.0) * edge * edge * shown, 0.0);
}

fn drops(in: Corner) -> vec4<f32> {
    let t = in.look.y;
    let seed = in.look.z * 311.0;
    var color = vec3(0.8);
    var cover = 0.0;
    // Two layers, coarse and fine, each flying apart at its own pace.
    for (var layer = 0; layer < 2; layer++) {
        let many = select(5.0, 9.0, layer == 1);
        let p = in.at * many + seed + f32(layer) * 17.0;
        let cell = floor(p);
        let pick = hash(cell);
        let middle = vec2(hash(cell + 31.0), hash(cell + 57.0)) * 0.5 + 0.25;
        let far = length((cell + 0.5 - seed - f32(layer) * 17.0) / many);
        let there = step(far * 0.9 + 0.12, pick) * step(far, 0.86);
        let wide = (0.07 + 0.17 * hash(cell + 83.0)) * (1.0 - 0.6 * t);
        let off = (fract(p) - middle) / vec2(wide, wide * 1.35);
        let round = smoothstep(1.0, 0.55, length(off)) * there;
        // Lit on the side the sun is on.
        let side = 0.75 + 0.35 * dot(off, in.sun.xy);
        color = mix(color, vec3(side), round);
        cover = max(cover, round);
    }
    let alpha = cover * in.tint.a * (1.0 - t * t);
    return vec4(color * in.tint.rgb * plain_light(in) * alpha, alpha);
}

@fragment
fn fragment(in: Corner) -> @location(0) vec4<f32> {
    var out: vec4<f32>;
    let look = i32(in.look.x + 0.5);
    sunshine = light.sunlight.rgb;
    if look <= BLAST || (look >= RING && look < GLINT) {
        sunshine *= sunlit(in.world, depth_ndc_to_view_z(in.position.z));
    }
    switch look {
        case PUFF: { out = puff(in, false); }
        case SPRAY: { out = puff(in, true); }
        case BLAST: { out = blast(in); }
        case FIRE: { out = burning_gas(in); }
        case FLAME: { out = flame(in); }
        case SPARK: { out = spark(in); }
        case FLASH: { out = flash(in); }
        case BEAM: { out = beam(in); }
        case RING: { out = ring(in); }
        case GLINT: { out = glint(in); }
        case MIRROR: { out = mirrored(in); }
        case GLOW: { out = glowing(in); }
        default: { out = drops(in); }
    }
    let depth = -depth_ndc_to_view_z(in.position.z);
    let size = in.sun.w;
    // The glow of mist is no veil before an eye within it.
    if look == GLINT {
        out *= mix(smoothstep(size * 0.5, size * 2.5, depth), 1.0, in.tint.a);
    }
    // Big ones thin out before the eye, instead of being cut by it.
    if look <= FIRE || look == GLINT || look == GLOW {
        out *= smoothstep(0.15, 0.4 + min(size, 3.0) * 0.8, depth);
    }
@if(DEPTH_PREPASS) {
    // Soft where they meet what is solid.
    if look <= FLAME || look == SPRAY || look == GLOW || (look == GLINT && size > 1.0) {
        let behind = -depth_ndc_to_view_z(max(prepass_depth(in.position, 0u), 1e-7));
        out *= clamp((behind - depth) / clamp(size * 0.45, 0.05, 2.5), 0.0, 1.0);
    }
}
@if(DISTANCE_FOG) {
    let clear_ = exp(-fog.be.x * distance(in.world, view.world_position.xyz));
    out = vec4(mix(fog.base_color.rgb * out.a, out.rgb, clear_), out.a);
}
    // The mist is drawn already, all of it as if behind this: what is before
    // it is put back where this covers it, and dims what shines through.
    out = vec4(out.rgb * (1.0 - in.mist.a) + in.mist.rgb * out.a, out.a);
    if max(max(out.r, out.g), max(out.b, out.a)) < 0.002 {
        discard;
    }
    return out;
}
