//! The rock of the Spires: cold dark stone in uneven beds, streaked where
//! water runs down, with moss wherever it is not sheer, the tide's mark at
//! its foot and snow on the highest heads. All of it follows from where the
//! surface lies and which way it faces, in the ground's own textures; the
//! mesh only says, in `uv.x`, how open the air in front of it is. The
//! sampling functions match `terrain/ground.wesl`.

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
};

// x: how wet the rock is, 0 to 1.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> weather: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var albedo_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var normal_sampler: sampler;

const WATER: f32 = -6.0;
// Metres one texture tile covers, as in `terrain/ground.rs`: flat kinds, then
// cliff kinds.
const TILE: vec2<f32> = vec2(7.0, 12.0);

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
        let side = sample_untiled(layer, vec2(q.z, -q.y), vec2(qx.z, -qx.y), vec2(qy.z, -qy.y));
        let b = tangent_normal(side.normal);
        albedo += side.albedo * facing.x;
        normal += vec3(b.z * n.x, b.y + n.y, b.x + n.z) * facing.x;
        roughness += side.normal.b * facing.x;
    }
    if facing.y > 0.0 {
        let side = sample_untiled(layer, q.xz, qx.xz, qy.xz);
        let b = tangent_normal(side.normal);
        albedo += side.albedo * facing.y;
        normal += vec3(b.x + n.x, b.z * n.y, -b.y + n.z) * facing.y;
        roughness += side.normal.b * facing.y;
    }
    if facing.z > 0.0 {
        let side = sample_untiled(layer, vec2(q.x, -q.y), vec2(qx.x, -qx.y), vec2(qy.x, -qy.y));
        let b = tangent_normal(side.normal);
        albedo += side.albedo * facing.z;
        normal += vec3(b.x + n.x, b.y + n.y, b.z * n.z) * facing.z;
        roughness += side.normal.b * facing.z;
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

// `b` over `a` by weight `w`, sharpened by both height maps as the ground's
// kinds are.
fn over(a: Surface, b: Surface, w: f32) -> Surface {
    let ha = 1.0 - w + a.albedo.a;
    let hb = w + b.albedo.a;
    let top = max(ha, hb);
    let wa = max(ha - top + 0.25, 0.0) * step(w, 0.998);
    let wb = max(hb - top + 0.25, 0.0) * step(0.002, w);
    let sum = max(wa + wb, 1e-4);
    return Surface(
        (a.albedo * wa + b.albedo * wb) / sum,
        normalize(a.normal * wa + b.normal * wb),
        (a.roughness * wa + b.roughness * wb) / sum,
    );
}

fn grey(color: vec3<f32>) -> vec3<f32> {
    return vec3(dot(color, vec3(0.33)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let d = Derivatives(dpdx(p), dpdy(p));
    let above = p.y - WATER;
    let wobble = value_noise(p.xz / 6.0) * 0.6 + value_noise(p.xz / 1.7) * 0.4;
    let up = n.y + (wobble - 0.5) * 0.26;
    let broad = value_noise3(vec3(p.x, p.y * 0.35, p.z) / 17.0);

    var s = from_three_sides(2, p, n, d);
    // Paler in some beds, and streaked where water runs down.
    let bed = value_noise(vec2((p.y + p.x * 0.05 - p.z * 0.03) / 2.3, floor(broad * 3.0)));
    let run = value_noise(vec2((p.x + p.z) / 1.6, p.y / 26.0)) * 0.7
        + value_noise(vec2((p.x - p.z) / 0.7, p.y / 15.0)) * 0.3;
    let streak = smoothstep(0.52, 0.85, run) * (1.0 - abs(n.y));
    var stone = mix(grey(s.albedo.rgb), s.albedo.rgb, 0.35)
        * mix(vec3(0.60, 0.66, 0.72), vec3(0.98, 1.0, 1.0), bed * 0.6 + broad * 0.4);
    stone *= 1.0 - 0.5 * streak;
    s.albedo = vec4(stone, s.albedo.a);

    // Moss on anything that is not sheer, creeping down the damp faces.
    let damp = smoothstep(0.45, 0.8, broad * 0.6 + wobble * 0.4);
    let moss = smoothstep(0.24, 0.62, up + damp * 0.30 - 0.10 * broad)
        * smoothstep(1.6, 4.5, above + wobble * 2.0) * 0.88;
    if moss > 0.002 {
        var green = from_above(0, p, n, d);
        let tint = mix(vec3(0.13, 0.21, 0.10), vec3(0.27, 0.35, 0.15), wobble * 0.5 + broad * 0.5);
        green.albedo = vec4(green.albedo.rgb * tint, green.albedo.a);
        s = over(s, green, moss);
    }
    let snow = smoothstep(0.42, 0.62, up) * smoothstep(88.0, 124.0, above + wobble * 22.0);
    if snow > 0.002 {
        s = over(s, from_above(4, p, n, d), snow);
    }
    // The tide's mark: black algae.
    let tide = smoothstep(2.6, 0.9, above + wobble * 0.9);
    var albedo = s.albedo.rgb * mix(vec3(1.0), vec3(0.30, 0.33, 0.30), tide);
    let patches = value_noise(p.xz / 23.0) * 0.6 + value_noise(p.xz / 7.0) * 0.4;
    albedo *= 0.86 + 0.28 * patches;

    // Rain darkens it; the tide keeps its foot wet.
    let wet = max(weather.x * (1.0 - snow), tide * 0.7);
    albedo *= 1.0 - 0.3 * weather.x * (1.0 - snow);
    pbr_input.material.base_color = vec4(albedo, 1.0);
    pbr_input.material.perceptual_roughness = mix(mix(0.72, 1.0, s.roughness), 0.38, wet * 0.6);
    pbr_input.N = normalize(s.normal);
@if(PREPASS_PIPELINE) {
    // Rays that start along a normal pointing into the rock would only meet
    // the rock itself, and leave the spot black.
    var face = normalize(cross(dpdx(in.world_position.xyz), dpdy(in.world_position.xyz)));
    face *= sign(dot(face, pbr_input.V));
    let inward = max(0.3 - dot(pbr_input.N, face), 0.0);
    pbr_input.N = normalize(pbr_input.N + face * inward);
}
    let open = clamp(in.uv.x, 0.0, 1.0);
    pbr_input.diffuse_occlusion = min(pbr_input.diffuse_occlusion, vec3(mix(0.12, 1.0, open)));
    pbr_input.specular_occlusion = min(pbr_input.specular_occlusion, open);

@if(PREPASS_PIPELINE)
    return deferred_output(in, pbr_input);
@else {
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
}
