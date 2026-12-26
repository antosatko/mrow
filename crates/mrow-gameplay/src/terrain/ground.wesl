//! The ground: eight ground kinds blended per pixel. Each vertex carries a
//! weight per kind (grass and dirt in `uv`, rock and sand in `uv_b`, asphalt
//! in a positive `color.a`, field soil in a positive tangent `w` and mud in
//! a negative one, snow is the rest) and a grass tint in `color.rgb`. The tangent's other parts are the
//! field's: the direction of its rows in `x` and `z`, its crop in `y`. In a
//! town it says how the asphalt kind is paved (`Paving` in
//! `height/cover.rs`) instead: its turn below x, 30 degrees for street
//! asphalt and 70 for cobbles (down to 2 where a road between places runs in),
//! and `z` over the length of `xy` the pavement, laid with slabs, with a
//! kerb where it is one half. A negative `color.a` is wild flowers on the grass: small
//! muted dots up close, where the blades mostly hide them, fading into a
//! flowered tint with distance, so they read from afar without popping in. Each texture's height map
//! sharpens the blend, so pebbles show through sand before it ends instead
//! of the two cross-fading. Flat kinds are projected from above; dirt and
//! rock are projected from three sides, since they cover the steep ground.
//! Projections from above, which cover most of what is seen, are sampled
//! without visible tiling (Inigo Quilez's "texture repetition", technique
//! 3): a smooth noise picks one of eight offsets per region, and two
//! neighbouring offsets are cross-faded.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::view,
};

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

struct Ground {
    // x: metres per tile of flat kinds, y: of cliff kinds; z, w: distance
    // from the camera where the ground starts to fade out and is gone.
    tile: vec4<f32>,
    // x: how wet the ground is, 0 to 1.
    wet: vec4<f32>,
    // Where this level of detail fades in (x to y) and out (z to w), in
    // metres from the camera (`lod.rs`).
    lod: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ground: Ground;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var albedo_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_texture: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var normal_sampler: sampler;

// A 4x4 Bayer matrix, one byte per column: Bevy's visibility-range dither.
const DITHER: vec4<u32> = vec4(0x0a020800u, 0x060e040cu, 0x09010b03u, 0x050d070fu);

// Whether a pixel is not drawn: past the ground's fade into the sky (by
// its distance across the land, so the far edge is a circle, not chunks),
// or outside this level of detail's band (by its distance from the camera,
// `lod.rs`). Both fade with a 4x4 ordered dither; a level fading in keeps
// exactly the pixels the one fading out drops.
fn cut(p: vec3<f32>, position: vec2<f32>) -> bool {
    let cell = vec2<u32>(position) % 4u;
    let threshold = f32(16u - ((DITHER[cell.y] >> (cell.x * 8u)) & 0xffu));
    if ground.tile.w > ground.tile.z {
        let distance = length(p.xz - view.world_position.xz);
        let fade = (distance - ground.tile.z) / (ground.tile.w - ground.tile.z);
        if fade * 16.0 >= threshold {
            return true;
        }
    }
    let distance = length(p - view.world_position);
    let fade_in = (distance - ground.lod.x) / (ground.lod.y - ground.lod.x);
    let fade_out = (distance - ground.lod.z) / (ground.lod.w - ground.lod.z);
    return fade_in * 16.0 < threshold || fade_out * 16.0 >= threshold;
}

// How much a kind's height map can push it over its neighbour, as weight.
const BLEND_DEPTH: f32 = 0.25;

struct Surface {
    albedo: vec4<f32>, // rgb colour, a height
    normal: vec3<f32>, // world space
    roughness: f32,
}

// Distance between the rows of a field, and between the wheel tracks a
// tractor leaves along them, in metres.
const ROW: f32 = 0.8;
const TRAMLINE: f32 = 18.0;
// What covers the soil of each crop, from afar: colour and share of the
// ground. Ploughed, stubble, greens, wheat.
const CROPS: array<vec4<f32>, 4> = array(
    vec4(0.0, 0.0, 0.0, 0.0),
    vec4(0.47, 0.35, 0.16, 0.62),
    vec4(0.06, 0.13, 0.04, 0.95),
    vec4(0.49, 0.36, 0.13, 0.92),
);

// The soil of a field, ridged along its rows, with its crop's colour over it.
// `rows` is the interpolated tangent, `footprint` the pixel's size in metres.
fn field_soil(p: vec3<f32>, n: vec3<f32>, d: Derivatives, rows: vec3<f32>, footprint: f32) -> Surface {
    var soil = from_above(6, p, n, d);
    let direction = normalize(rows.xz + vec2(1e-5, 0.0));
    let across = vec2(-direction.y, direction.x);
    // A little wander keeps the rows from looking ruled.
    let s = dot(p.xz, across) + 0.12 * value_noise(p.xz / 5.0);
    let phase = s * 6.2831853 / ROW;
    let ridge = 0.5 + 0.5 * cos(phase);
    let near = 1.0 - smoothstep(ROW * 0.15, ROW * 0.5, footprint);
    let slope = sin(phase) * 0.45 * near;
    soil.normal = normalize(soil.normal + vec3(across.x, 0.0, across.y) * slope);
    var albedo = soil.albedo.rgb * mix(0.85, 0.6 + 0.5 * ridge, near);

    let crop = CROPS[clamp(i32(round(normalize(rows).y * 4.0)), 0, 3)];
    // The crop stands on the ridges; far off they run together.
    let cover = crop.a * mix(1.0, smoothstep(0.1, 0.6, ridge), near);
    albedo = mix(albedo, crop.rgb * (0.75 + 0.5 * soil.albedo.a), cover);
    let lane = abs(fract(s / TRAMLINE) - 0.5) * TRAMLINE;
    let wheels = 1.0 - smoothstep(0.2, 0.45 + footprint, abs(lane - 0.9));
    albedo *= 1.0 - 0.35 * wheels * (1.0 - smoothstep(0.5, 2.5, footprint));
    return Surface(vec4(albedo, mix(soil.albedo.a, ridge, 0.5 * near)), soil.normal, soil.roughness);
}

// Mud: the dirt texture darkened, browner, smoothed, and glossy, as soaked
// earth is.
fn wet_mud(p: vec3<f32>, n: vec3<f32>, d: Derivatives) -> Surface {
    let dirt = from_above(1, p, n, d);
    let albedo = dirt.albedo.rgb * vec3(0.5, 0.46, 0.4);
    return Surface(vec4(albedo, dirt.albedo.a * 0.6), normalize(mix(dirt.normal, n, 0.6)), 0.0);
}

fn tangent_normal(texel: vec4<f32>) -> vec3<f32> {
    let xy = texel.xy * 2.0 - 1.0;
    return vec3(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
}

// Screen-space derivatives of the world position, taken once at the top of
// the fragment, where every pixel of a quad still runs, so kinds can be
// sampled only where they show.
struct Derivatives {
    dx: vec3<f32>,
    dy: vec3<f32>,
}

struct Texels {
    albedo: vec4<f32>,
    normal: vec4<f32>,
}

// Both textures of a layer at `uv`, without the grid of repeats.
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

// Metres one texture tile of the town's paving covers: street asphalt,
// cobbles, slabs. Larger than life, to read from a moving car; the tile of
// cobbles holds twice as many stones across as its source.
const PAVING_TILE: vec3<f32> = vec3(7.0, 4.0, 5.0);

// A regular paving projected from above, repeating as laid: the offsets that
// hide the tiling of natural ground would break its joints.
fn paving_above(layer: i32, tile: f32, p: vec3<f32>, n: vec3<f32>, d: Derivatives) -> Surface {
    let scale = 1.0 / tile;
    let uv = p.xz * scale;
    let a = textureSampleGrad(albedo_texture, albedo_sampler, uv, layer, d.dx.xz * scale, d.dy.xz * scale);
    let t = textureSampleGrad(normal_texture, normal_sampler, uv, layer, d.dx.xz * scale, d.dy.xz * scale);
    let tn = tangent_normal(t);
    let normal = normalize(vec3(tn.x + n.x, tn.z * n.y, -tn.y + n.z));
    return Surface(a, normal, t.b);
}

// Colour of the kerb stones between street and pavement, and their width
// in metres.
const KERB: vec3<f32> = vec3(0.56, 0.55, 0.52);
const KERB_WIDTH: f32 = 0.22;

// A step from 0 to 1 where `x` crosses 0, a pixel wide.
fn sharp(x: f32) -> f32 {
    let w = max(fwidth(x), 1e-4);
    return clamp(x / w + 0.5, 0.0, 1.0);
}

// One kind projected from above. Texture up is world -Z.
fn from_above(layer: i32, p: vec3<f32>, n: vec3<f32>, d: Derivatives) -> Surface {
    let scale = 1.0 / ground.tile.x;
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
    let scale = 1.0 / ground.tile.y;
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

// Integer hash of a lattice point: exact at any distance from the origin,
// unlike sin()-based hashes, which turn blocky far out.
fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(p));
    var h = (q.x * 1597334677u) ^ (q.y * 3812015801u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h) / 4294967295.0;
}

// Grassy ground takes on the colour of the blade mass that stands on it
// near the car (self-shaded, deeper and more saturated than flat ground in
// the sun), so the edge of the drawn grass does not read as a step.
const GRASS_MASS: vec3<f32> = vec3(0.50, 0.56, 0.22);

// Size of the cells wild flowers are scattered in (one flower at most
// each), in metres, and the flowers' muted colours: white, yellow, lilac.
const FLOWER_CELL: f32 = 0.45;
const FLOWER_WHITE: vec3<f32> = vec3(0.80, 0.79, 0.72);
const FLOWER_YELLOW: vec3<f32> = vec3(0.78, 0.68, 0.32);
const FLOWER_LILAC: vec3<f32> = vec3(0.58, 0.52, 0.70);

// The flower over `p`, if any: its colour and how much of the pixel it
// covers. `amount` (0 to 1) is how thickly they grow; `blur` is the pixel's
// footprint in metres, which softens the dot's edge.
fn flower_at(p: vec2<f32>, amount: f32, blur: f32) -> vec4<f32> {
    let q = p / FLOWER_CELL;
    let cell = floor(q);
    let pick = hash(cell);
    let jitter = vec2(hash(cell + vec2(17.0, -31.0)), hash(cell + vec2(-5.0, 11.0)));
    let center = (cell + 0.2 + 0.6 * jitter) * FLOWER_CELL;
    let radius = 0.04 + 0.025 * jitter.x;
    // Far away a flower would shrink below a pixel and vanish: it stays a
    // speck about half a pixel across, fainter as it would have been
    // smaller, so a meadow keeps its scattered colour without fat dots.
    let shown = max(radius, blur * 0.5);
    let faint = clamp(radius / shown, 0.5, 1.0);
    let present = select(0.0, 1.0, pick < amount * 0.85);
    let cover = (1.0 - smoothstep(shown - blur * 0.5, shown + blur * 0.5, distance(p, center))) * present * faint;
    let color = select(
        select(FLOWER_LILAC, FLOWER_YELLOW, jitter.y < 0.66),
        FLOWER_WHITE,
        jitter.y < 0.33,
    );
    return vec4(color, cover);
}

// Smooth value noise, for large-scale variation that hides tiling.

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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.world_position.xyz;
    if cut(p, in.position.xy) {
        discard;
    }
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let n = normalize(in.world_normal);

    // The pixel's footprint on the ground, taken here where every pixel of
    // a quad still runs (derivatives need that).
    let d = Derivatives(dpdx(p), dpdy(p));
    let footprint = max(length(d.dx.xz), length(d.dy.xz));
    let laid = max(in.color.a, 0.0);
    let flowers = max(-in.color.a, 0.0);
    let soil = clamp(in.world_tangent.w, 0.0, 1.0);
    let mud = clamp(-in.world_tangent.w, 0.0, 1.0);
    // A town's paving, read from the tangent (all of it here, where every
    // pixel of a quad runs, as `sharp` takes derivatives).
    let t = in.world_tangent.xyz;
    let town = select(0.0, 1.0, t.y < -0.02 && soil < 0.001);
    // In a town, where the vertices carry the distance to each edge, paving
    // meets the ground along a crisp line instead of a blend; the ground's
    // other kinds give way in proportion.
    let asphalt = mix(laid, sharp(laid - 0.5), town);
    let rest = select(1.0, (1.0 - asphalt) / max(1.0 - laid, 1e-4), town > 0.5);
    let grass = in.uv.x * rest;
    let dirt = in.uv.y * rest;
    let rock = in.uv_b.x * rest;
    let sand = in.uv_b.y * rest;
    let snow = max(1.0 - in.uv.x - in.uv.y - in.uv_b.x - in.uv_b.y - laid - soil - mud, 0.0) * rest;
    let turn = degrees(atan2(-t.y, t.x));
    let pavement = t.z / max(length(t.xy), 1e-4) / 0.8;
    let slab = sharp(pavement - 0.5) * town;
    let cobbled = sharp(turn - 50.0);
    let own = clamp((turn - 2.0) / 28.0, 0.0, 1.0) * town;
    // The kerb: pavement within half its width of one half, measured in
    // metres by how fast the pavement changes across the ground.
    let per_metre = length(vec2(dpdx(pavement), dpdy(pavement))) / max(footprint, 1e-4);
    let from_kerb = abs(pavement - 0.5) / max(per_metre, 0.05);
    let kerb = (1.0 - sharp(from_kerb - KERB_WIDTH / 2.0)) * town * smoothstep(0.5, 0.8, asphalt);
    let road = asphalt * (1.0 - slab) * (1.0 - own);
    let street = asphalt * (1.0 - slab) * own * (1.0 - cobbled);
    let cobbles = asphalt * (1.0 - slab) * own * cobbled;
    let slabs = asphalt * slab;
    let weights = array<f32, 11>(grass, dirt, rock, sand, snow, road, soil, mud, street, cobbles, slabs);
    // Only kinds with weight are sampled; most pixels show one to three of
    // the eleven, and the blend below ignores the rest.
    var layers: array<Surface, 11>;
    if weights[0] > 0.001 { layers[0] = from_above(0, p, n, d); }
    if weights[1] > 0.001 { layers[1] = from_three_sides(1, p, n, d); }
    if weights[2] > 0.001 { layers[2] = from_three_sides(2, p, n, d); }
    if weights[3] > 0.001 { layers[3] = from_above(3, p, n, d); }
    if weights[4] > 0.001 { layers[4] = from_above(4, p, n, d); }
    if weights[5] > 0.001 { layers[5] = from_above(5, p, n, d); }
    if weights[6] > 0.001 { layers[6] = field_soil(p, n, d, in.world_tangent.xyz, footprint); }
    if weights[7] > 0.001 { layers[7] = wet_mud(p, n, d); }
    if weights[8] > 0.001 { layers[8] = paving_above(7, PAVING_TILE.x, p, n, d); }
    if weights[9] > 0.001 {
        // Darker than the slabs beside them, as worn setts are.
        layers[9] = paving_above(8, PAVING_TILE.y, p, n, d);
        layers[9].albedo = vec4(layers[9].albedo.rgb * 0.72, layers[9].albedo.a);
    }
    if weights[10] > 0.001 { layers[10] = paving_above(9, PAVING_TILE.z, p, n, d); }

    // Height blend: the kinds whose weight plus height is near the top win.
    var top = 0.0;
    for (var i = 0; i < 11; i++) {
        if weights[i] > 0.001 {
            top = max(top, weights[i] + layers[i].albedo.a);
        }
    }
    var total = 0.0;
    var albedo = vec3(0.0);
    var normal = vec3(0.0);
    var roughness = 0.0;
    for (var i = 0; i < 11; i++) {
        let w = select(0.0, max(weights[i] + layers[i].albedo.a - top + BLEND_DEPTH, 0.0), weights[i] > 0.001);
        total += w;
        albedo += layers[i].albedo.rgb * w;
        normal += layers[i].normal * w;
        roughness += layers[i].roughness * w;
    }
    albedo /= max(total, 1e-4);
    roughness /= max(total, 1e-4);

    // Biome tint on the grass, then broad patches of lighter and darker
    // ground so the tiles do not line up into a pattern.
    let grass_share = select(0.0, max(weights[0] + layers[0].albedo.a - top + BLEND_DEPTH, 0.0) / max(total, 1e-4), weights[0] > 0.001);
    albedo *= mix(vec3(1.0), in.color.rgb * GRASS_MASS, grass_share);
    // Wild flowers: dots where a pixel is small next to them, and their
    // average colour, a little stronger than their share of the ground
    // so a meadow reads as flowered, where it is not.
    let flower = flower_at(p.xz, flowers, footprint);
    let far = smoothstep(0.08, 0.3, footprint);
    let near_flower = mix(albedo, flower.rgb, flower.a * (1.0 - far));
    let average = (FLOWER_WHITE + FLOWER_YELLOW + FLOWER_LILAC) / 3.0;
    albedo = mix(near_flower, average, flowers * 0.2 * far * grass_share);
    albedo = mix(albedo, KERB * (0.9 + 0.2 * value_noise(p.xz * 3.0)), kerb);
    let patches = value_noise(p.xz / 23.0) * 0.6 + value_noise(p.xz / 7.0) * 0.4;
    albedo *= 0.86 + 0.28 * patches;

    // Rain darkens the ground and gives it a sheen, most on asphalt, where
    // water stands in broad shallow patches. Snow stays as it is.
    let wet = ground.wet.x * (1.0 - snow) * smoothstep(0.5, 0.8, n.y);
    albedo *= 1.0 - 0.42 * wet;
    let puddles = smoothstep(0.35, 0.65, patches) * asphalt;
    // Mud shines a little even when it is not raining.
    let mud_share = select(0.0, max(weights[7] + layers[7].albedo.a - top + BLEND_DEPTH, 0.0) / max(total, 1e-4), weights[7] > 0.001);
    let sheen = max(wet * mix(0.25, 1.0, puddles), 0.4 * mud_share);

    pbr_input.material.base_color = vec4(albedo, 1.0);
    // The scanned roughness maps run glossy (grass averages 0.46), which
    // reads as wet plastic under sky reflections. Keep their variation, but
    // in the matte range real ground has.
    pbr_input.material.perceptual_roughness = mix(mix(0.72, 1.0, roughness), 0.16, sheen);
    // Standing water lies flat over the bumps.
    pbr_input.N = normalize(mix(normalize(normal), n, sheen * 0.8));

@if(PREPASS_PIPELINE)
    return deferred_output(in, pbr_input);
@else {
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
    return out;
}
}
