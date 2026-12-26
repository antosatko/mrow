//! The rock of the Reefs: warm grey stone in tilted beds, or dark basalt
//! columns, with the life of a rocky shore in belts above the water: weed,
//! barnacles, black lichen, orange lichen, and turf on the heads. What the
//! waves wash glistens and runs white as they fall back. All of it follows
//! from where the surface lies and which way it faces; the mesh says how
//! open the air before it is (`uv.x`; its whole part is the look of a
//! column) and how many seconds after they left the open sea waves reach it
//! (`uv.y`, 0 where none do). The sampling functions match
//! `terrain/ground.wesl`.

import bevy_pbr::render::pbr_fragment::pbr_input_from_standard_material;
@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

// Drawn deferred, for raytracing, this runs in the prepass and leaves the
// lighting to later.
@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::globals,
};

struct Rock {
    // x: how wet the weather made it; y: 1 for basalt.
    state: vec4<f32>,
    // Upright to the beds.
    dip: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> rock: Rock;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var albedo_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var normal_sampler: sampler;

const WATER: f32 = -6.0;
// Metres one texture tile covers: flat kinds, then cliff kinds.
const TILE: vec2<f32> = vec2(3.5, 6.0);
// Thickness of a bed of stone, as in `terrain/reefs/crag.rs`.
const BED: f32 = 2.7;
// The waves' clock, as in `terrain/reefs/surf.rs`.
const PERIOD: f32 = 6.0;
const CREST: f32 = 0.42;

struct Surface {
    albedo: vec4<f32>, // rgb colour, a height
    normal: vec3<f32>, // world space
    roughness: f32,
}

struct Derivatives {
    dx: vec3<f32>,
    dy: vec3<f32>,
}

struct Texels {
    albedo: vec4<f32>,
    normal: vec4<f32>,
}

fn tangent_normal(texel: vec4<f32>) -> vec3<f32> {
    let xy = texel.xy * 2.0 - 1.0;
    return vec3(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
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

fn sample_untiled(layer: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> Texels {
    let pick = value_noise(uv * 0.11) * 8.0;
    let first = floor(pick);
    // Near either end only one offset shows: half the reads.
    let between = fract(pick);
    if between < 0.1 || between > 0.9 {
        let offset = sin(vec2(3.0, 7.0) * (first + step(0.5, between)));
        return Texels(
            textureSampleGrad(albedo_texture, albedo_sampler, uv + offset, layer, dx, dy),
            textureSampleGrad(normal_texture, normal_sampler, uv + offset, layer, dx, dy),
        );
    }
    let offset_a = sin(vec2(3.0, 7.0) * first);
    let offset_b = sin(vec2(3.0, 7.0) * (first + 1.0));
    let albedo_a = textureSampleGrad(albedo_texture, albedo_sampler, uv + offset_a, layer, dx, dy);
    let albedo_b = textureSampleGrad(albedo_texture, albedo_sampler, uv + offset_b, layer, dx, dy);
    let normal_a = textureSampleGrad(normal_texture, normal_sampler, uv + offset_a, layer, dx, dy);
    let normal_b = textureSampleGrad(normal_texture, normal_sampler, uv + offset_b, layer, dx, dy);
    // Cross-fade, nudged by the colour difference so the seam follows
    // the texture's own detail instead of a soft band.
    let difference = albedo_a.rgb - albedo_b.rgb;
    let fade = smoothstep(0.2, 0.8, between - 0.1 * (difference.r + difference.g + difference.b));
    return Texels(mix(albedo_a, albedo_b, fade), mix(normal_a, normal_b, fade));
}

fn from_above(layer: i32, p: vec3<f32>, n: vec3<f32>, d: Derivatives) -> Surface {
    let scale = 1.0 / TILE.x;
    let texels = sample_untiled(layer, p.xz * scale, d.dx.xz * scale, d.dy.xz * scale);
    let a = texels.albedo;
    let t = texels.normal;
    let tn = tangent_normal(t);
    // Whiteout blend of the texture's bump onto the surface normal.
    let normal = normalize(vec3(tn.x + n.x, tn.z * n.y, -tn.y + n.z));
    return Surface(a, normal, t.b);
}

// One kind projected along X, Y and Z, blended by the surface's facing;
// sides that hardly show are left out.
fn from_three_sides(layer: i32, p: vec3<f32>, n: vec3<f32>, d: Derivatives) -> Surface {
    var facing = max(pow(abs(n), vec3(4.0)) - 0.02, vec3(0.0));
    facing /= facing.x + facing.y + facing.z;
    let scale = 1.0 / TILE.y;
    let q = p * scale;
    let qx = d.dx * scale;
    let qy = d.dy * scale;
    var albedo = vec4(0.0);
    var normal = vec3(0.0);
    var roughness = 0.0;
    if facing.x > 0.0 {
        let uv = vec2(q.z, -q.y);
        let a = textureSampleGrad(albedo_texture, albedo_sampler, uv, layer, vec2(qx.z, -qx.y), vec2(qy.z, -qy.y));
        let t = textureSampleGrad(normal_texture, normal_sampler, uv, layer, vec2(qx.z, -qx.y), vec2(qy.z, -qy.y));
        let b = tangent_normal(t);
        albedo += a * facing.x;
        normal += vec3(b.z * n.x, b.y + n.y, b.x + n.z) * facing.x;
        roughness += t.b * facing.x;
    }
    if facing.y > 0.0 {
        let texels = sample_untiled(layer, q.xz, qx.xz, qy.xz);
        let b = tangent_normal(texels.normal);
        albedo += texels.albedo * facing.y;
        normal += vec3(b.x + n.x, b.z * n.y, -b.y + n.z) * facing.y;
        roughness += texels.normal.b * facing.y;
    }
    if facing.z > 0.0 {
        let uv = vec2(q.x, -q.y);
        let a = textureSampleGrad(albedo_texture, albedo_sampler, uv, layer, vec2(qx.x, -qx.y), vec2(qy.x, -qy.y));
        let t = textureSampleGrad(normal_texture, normal_sampler, uv, layer, vec2(qx.x, -qx.y), vec2(qy.x, -qy.y));
        let b = tangent_normal(t);
        albedo += a * facing.z;
        normal += vec3(b.x + n.x, b.y + n.y, b.z * n.z) * facing.z;
        roughness += t.b * facing.z;
    }
    return Surface(albedo, normalize(normal), roughness);
}

// Value noise in space, from two layers of the flat one.
fn value_noise3(p: vec3<f32>) -> f32 {
    let i = floor(p.y);
    let f = p.y - i;
    return mix(
        value_noise(p.xz + i * vec2(37.0, 17.0)),
        value_noise(p.xz + (i + 1.0) * vec2(37.0, 17.0)),
        f * f * (3.0 - 2.0 * f),
    );
}

fn grey(color: vec3<f32>) -> vec3<f32> {
    return vec3(dot(color, vec3(0.33)));
}

// How big a wave is, as in `terrain/reefs/surf.rs`.
fn wave_size(index: f32) -> f32 {
    return 0.72 + 0.28 * sin(index * 2.1 + 2.0 * sin(index * 0.7));
}

// 1 inside a belt from `low` to `high`, `soft` metres at its edges.
fn belt(y: f32, low: f32, high: f32, soft: f32) -> f32 {
    return smoothstep(low - soft, low + soft, y) * smoothstep(high + soft, high - soft, y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let d = Derivatives(dpdx(p), dpdy(p));
    let footprint = max(length(d.dx), length(d.dy));
    let above = p.y - WATER;
    let basalt = rock.state.y;
    let look = floor(in.uv.x);
    let open = clamp(fract(in.uv.x), 0.0, 1.0);
    let small = value_noise(p.xz * 1.9 + p.y * 1.3);
    let wobble = value_noise(p.xz / 6.0 + p.y * 0.11) * 0.6 + small * 0.4;
    let broad = value_noise3(vec3(p.x, p.y * 0.5, p.z) / 15.0);
    let up = n.y + (wobble - 0.5) * 0.24;

    var s = from_three_sides(2, p, n, d);
    let stone = mix(grey(s.albedo.rgb), s.albedo.rgb, 0.3);
    if basalt < 0.5 {
        // The beds: grey, buff and rust by turns, darker toward their foot.
        let level = (dot(p, rock.dip.xyz) * 1.06 + (broad - 0.5) * 3.2) / BED;
        let bed = floor(level);
        let part = level - bed;
        let kind = hash(vec2(bed, 3.0));
        let next = hash(vec2(bed + 1.0, 3.0));
        let shade = mix(kind, next, smoothstep(0.86, 1.0, part));
        let buff = mix(vec3(0.62, 0.63, 0.64), vec3(1.08, 0.98, 0.82), shade);
        let rust = smoothstep(0.72, 0.95, shade) * smoothstep(0.35, 0.75, broad + small * 0.3);
        var tone = mix(buff, vec3(1.02, 0.70, 0.46), rust * 0.65);
        // Thin seams within a bed, where they can be made out.
        let seam = value_noise(vec2(level * 9.0, broad * 6.0));
        tone *= mix(1.0, 0.78 + 0.44 * seam, 1.0 - smoothstep(0.1, 0.5, footprint));
        tone *= 1.0 - 0.35 * smoothstep(0.80, 0.92, part) * smoothstep(1.0, 0.94, part);
        s.albedo = vec4(stone * tone * 1.12, s.albedo.a);
    } else {
        // Each column a little unlike the next, cracked across, paler where
        // its head is worn.
        let own = hash(vec2(look, 11.0));
        let tint = mix(vec3(0.42, 0.43, 0.46), vec3(0.66, 0.60, 0.53), own);
        let height = p.y / (0.9 + 0.5 * hash(vec2(look, 5.0))) + own * 7.0 + 0.10 * small;
        let crack = abs(fract(height) - 0.5) * 2.0;
        let line = smoothstep(0.90 - min(footprint * 0.8, 0.3), 0.985, crack) * (1.0 - smoothstep(0.35, 0.7, abs(n.y)));
        let drum = 0.86 + 0.24 * hash(vec2(floor(height + 0.5), look));
        s.albedo = vec4(stone * tint * drum * (1.0 - 0.6 * line) * mix(1.0, 1.22, smoothstep(0.7, 0.95, n.y)), s.albedo.a);
        s.normal = normalize(s.normal + vec3(0.0, sign(fract(height) - 0.5) * line * 0.7, 0.0));
    }
    // Streaked where water runs down.
    let run = value_noise(vec2((p.x + p.z) / 1.3, p.y / 19.0)) * 0.65
        + value_noise(vec2((p.x - p.z) / 0.6, p.y / 11.0)) * 0.35;
    let sheer = 1.0 - abs(n.y);
    var albedo = s.albedo.rgb * (1.0 - 0.42 * smoothstep(0.52, 0.85, run) * sheer);
    var normal = s.normal;
    var roughness = mix(0.70, 1.0, s.roughness);
    let height = s.albedo.a;

    // Turf on the heads and in sheltered hollows of the brow, with pink
    // thrift in it; birds whiten the ledges below.
    let head = smoothstep(4.5, 7.5, above + wobble * 3.0);
    let turf = smoothstep(0.62, 0.86, up + broad * 0.22 - 0.08) * head * (1.0 - 0.75 * basalt)
        * select(1.0, 0.0, basalt < 0.5 && look > 0.5);
    let guano = smoothstep(0.60, 0.78, run * 0.7 + broad * 0.45) * smoothstep(8.0, 13.0, above) * smoothstep(0.95, 0.45, up);
    albedo = mix(albedo, vec3(0.70, 0.69, 0.64), guano * 0.55 * smoothstep(0.25, 0.6, height + 0.2));

    // Orange lichen, in blotches where the sun gets to; pale grey between.
    let blotch = value_noise3(p * 1.15) * 0.6 + value_noise3(p * 3.7) * 0.4;
    let orange = belt(above + (wobble - 0.5) * 3.0, 3.6, 10.5, 1.6)
        * smoothstep(0.55, 0.70, blotch + broad * 0.18 - 0.07) * smoothstep(-0.25, 0.35, up) * smoothstep(0.3, 0.8, open);
    albedo = mix(albedo, vec3(0.50, 0.31, 0.075) * (0.55 + 0.8 * height), orange * 0.62);
    let pale = smoothstep(0.62, 0.74, value_noise3(p * 0.9 + 31.0) * 0.6 + value_noise3(p * 2.9) * 0.4) * smoothstep(5.0, 8.0, above);
    albedo = mix(albedo, vec3(0.52, 0.55, 0.50), pale * 0.35);
    // Black lichen, a ragged belt the spray keeps.
    let ragged = above + (wobble - 0.5) * 2.0 + (broad - 0.5) * 1.6;
    let black = belt(ragged, 1.9, 3.7, 0.55);
    albedo *= mix(vec3(1.0), vec3(0.24, 0.25, 0.25), black * 0.88);
    // Barnacles, crowded into a pale crust.
    let crowd = value_noise3(p * 9.0) * 0.6 + value_noise3(p * 23.0) * 0.4;
    let near = 1.0 - smoothstep(0.02, 0.12, footprint);
    let crust = belt(ragged, 1.05, 1.95, 0.28) * mix(0.62, smoothstep(0.38, 0.62, crowd), near);
    albedo = mix(albedo, vec3(0.60, 0.585, 0.53) * (0.65 + 0.6 * crowd), crust * 0.75);
    // Weed: brown wrack over what the tide covers, bright green on the
    // flats, red-brown kelp below.
    let weed = smoothstep(1.35, 0.55, ragged) * smoothstep(-0.55, 0.15, up + wobble * 0.5 - 0.2);
    let hanging = value_noise(vec2((p.x + p.z) * 5.0, p.y * 1.1)) * 0.6 + value_noise3(p * 6.0) * 0.4;
    let wrack = mix(vec3(0.050, 0.046, 0.018), vec3(0.135, 0.108, 0.038), hanging);
    let green = smoothstep(0.52, 0.72, broad * 0.5 + wobble * 0.5) * smoothstep(0.55, 0.85, up);
    let cover = weed * smoothstep(0.22, 0.46, hanging * 0.7 + broad * 0.4);
    albedo = mix(albedo, mix(wrack, vec3(0.14, 0.27, 0.045) * (0.6 + 0.8 * hanging), green), cover * 0.92);
    albedo *= mix(vec3(1.0), vec3(0.55, 0.60, 0.50), smoothstep(0.4, -0.6, above) * (1.0 - cover));

    if turf > 0.002 {
        var grass = from_above(0, p, n, d);
        let mass = mix(vec3(0.42, 0.48, 0.20), vec3(0.60, 0.56, 0.27), wobble);
        let thrift = smoothstep(0.66, 0.78, value_noise(p.xz * 0.55 + 7.0) * 0.55 + small * 0.45)
            * step(0.45, value_noise(p.xz * 11.0));
        let sward = mix(grass.albedo.rgb * mass, vec3(0.66, 0.30, 0.42), thrift * 0.55);
        let w = smoothstep(0.35, 0.65, turf + (grass.albedo.a - height) * 0.3);
        albedo = mix(albedo, sward, w);
        normal = normalize(mix(normal, grass.normal, w));
        roughness = mix(roughness, 0.95, w);
    }
    let patches = value_noise(p.xz / 23.0) * 0.6 + value_noise(p.xz / 7.0) * 0.4;
    albedo *= 0.86 + 0.28 * patches;

    // Wet: from rain, from the tide, and from the last wave, whose mark
    // falls as it runs off.
    var washed = smoothstep(0.9, 0.1, above + wobble * 0.5);
    var white = 0.0;
@if(!PREPASS_PIPELINE) {
    if in.uv.y > 0.0 && above < 7.0 {
        let turns = (globals.time - in.uv.y) / PERIOD - CREST;
        let since = fract(turns) * PERIOD;
        let reach = 3.4 * wave_size(floor(turns)) * (0.7 + 0.6 * broad);
        // Thrown up at once, then running down.
        let line = reach * smoothstep(0.0, 0.35, since) * exp(-max(since - 0.35, 0.0) * 0.5);
        let dry = reach * exp(-since * 0.16);
        washed = max(washed, smoothstep(dry + 0.5, dry - 0.6, above + wobble));
        // Threads of white water, sliding down the face.
        let slide = p.y * 1.4 + since * (1.6 + sheer * 2.4);
        let threads = value_noise(vec2((p.x + p.z * 0.7) * 3.1, slide * 0.55)) * 0.55
            + value_noise(vec2((p.z - p.x * 0.7) * 6.3, slide * 0.9)) * 0.45;
        let thin = 0.40 + 0.11 * since;
        white = smoothstep(thin, thin + 0.16, threads) * smoothstep(line + 0.35, line - 0.5, above + wobble * 0.8)
            * smoothstep(5.2, 2.5, since) * smoothstep(-0.4, 0.15, n.y + 0.3);
    }
}
    let wet = max(rock.state.x, washed);
    albedo *= 1.0 - 0.38 * wet;
    roughness = mix(roughness, 0.20 + 0.25 * s.roughness, wet * 0.85);
    albedo = mix(albedo, vec3(0.86, 0.90, 0.91), white * 0.85);
    roughness = mix(roughness, 0.8, white);

    pbr_input.material.base_color = vec4(albedo, 1.0);
    pbr_input.material.perceptual_roughness = roughness;
    pbr_input.N = normalize(normal);
@if(PREPASS_PIPELINE) {
    // Rays that start along a normal pointing into the rock would only meet
    // the rock itself, and leave the spot black.
    var face = normalize(cross(dpdx(in.world_position.xyz), dpdy(in.world_position.xyz)));
    face *= sign(dot(face, pbr_input.V));
    let inward = max(0.3 - dot(pbr_input.N, face), 0.0);
    pbr_input.N = normalize(pbr_input.N + face * inward);
}
    let air = mix(0.16, 1.0, open);
    pbr_input.diffuse_occlusion = min(pbr_input.diffuse_occlusion, vec3(air));
    pbr_input.specular_occlusion = min(pbr_input.specular_occlusion, open);

@if(PREPASS_PIPELINE)
    return deferred_output(in, pbr_input);
@else {
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
}
